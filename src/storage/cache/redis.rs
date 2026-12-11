use async_trait::async_trait;
use redis::AsyncCommands;
use redis::aio::MultiplexedConnection;
use sha2::{Digest, Sha256};
use std::time::Duration;

use super::{CacheError, CachedInvitation, InvitationRepository, RateLimitRepository, SessionRepository, invitation_code_hash};

const CREATE_INVITATION_SCRIPT: &str = r#"
    if redis.call('EXISTS', KEYS[1]) == 1 or redis.call('EXISTS', KEYS[2]) == 1 or redis.call('EXISTS', KEYS[3]) == 1 then
        return 0
    end
    redis.call('SET', KEYS[1], ARGV[1], 'PX', ARGV[3])
    redis.call('SET', KEYS[2], ARGV[2], 'PX', ARGV[3])
    redis.call('SET', KEYS[3], ARGV[2], 'PX', ARGV[3])
    redis.call('SADD', KEYS[4], ARGV[4])
    local index_ttl = redis.call('PTTL', KEYS[4])
    if index_ttl < tonumber(ARGV[3]) then
        redis.call('PEXPIRE', KEYS[4], ARGV[3])
    end
    return 1
"#;

/// Redis-backed implementation of the storage repositories.
///
/// `RedisCache` owns a multiplexed Redis connection which can be cloned
/// for individual operations. This allows multiple async tasks to use
/// the cache concurrently without creating a new Redis connection for
/// every operation.
pub struct RedisCache {
    connection: MultiplexedConnection,
}

impl RedisCache {
    /// Creates a new `RedisCache` and establishes a connection to Redis.
    ///
    /// `url` is expected to be a Redis connection URL, for example:
    /// `redis://localhost:6379`.
    pub async fn new(url: &str) -> Result<Self, CacheError> {
        // Create a Redis client from the supplied connection URL.
        //
        // Creating the client itself does not perform the actual
        // connection; the connection is established below.
        let client = redis::Client::open(url)?;

        // Establish an asynchronous, multiplexed connection to Redis.
        //
        // A multiplexed connection allows multiple commands to be
        // processed concurrently over the same underlying connection.
        let connection = client.get_multiplexed_async_connection().await?;

        Ok(Self { connection })
    }
}

#[async_trait]
impl SessionRepository for RedisCache {
    /// Retrieves a value from Redis by its key.
    ///
    /// Returns `None` when the key does not exist.
    async fn get_session(&self, key: &str) -> Result<Option<Vec<u8>>, CacheError> {
        // Clone the multiplexed connection for this operation.
        //
        // MultiplexedConnection is cheap to clone and the clones can
        // safely be used by different async tasks.
        let mut connection = self.connection.clone();

        // Redis stores the value as bytes here.
        //
        // The expected return type is Option<Vec<u8>>:
        //
        //     Some(bytes) -> key exists
        //     None        -> key does not exist
        let value = connection.get(key).await?;

        Ok(value)
    }

    /// Stores a value in Redis with a time-to-live.
    ///
    /// Once `ttl` expires, Redis automatically removes the key.
    async fn store_session(&self, key: &str, value: &[u8], ttl: Duration) -> Result<(), CacheError> {
        // Clone the shared multiplexed connection for this operation.
        let mut connection = self.connection.clone();

        // Convert Rust's Duration into seconds for Redis.
        let ttl_seconds = ttl.as_secs();

        // Store the value and give the key an expiration time.
        //
        // Redis returns a successful response that we don't need,
        // so explicitly tell Rust that we expect `()`.
        //
        // The explicit type is also necessary because newer Rust
        // versions may otherwise fail to infer the Redis response type.
        let _: () = connection.set_ex(key, value, ttl_seconds).await?;

        Ok(())
    }

    /// Deletes a value from Redis by its key.
    async fn delete_session(&self, key: &str) -> Result<(), CacheError> {
        // Clone the multiplexed connection for this operation.
        let mut connection = self.connection.clone();

        // DEL returns the number of keys that were removed.
        //
        // We don't need that number for our Cache abstraction,
        // so explicitly discard the response as `()`.
        let _: () = connection.del(key).await?;

        Ok(())
    }
}

#[async_trait]
impl RateLimitRepository for RedisCache {
    /// Atomically increments a counter and sets its fixed-window expiry only on first use.
    async fn increment_with_expiry(&self, key: &str, ttl: Duration) -> Result<(u64, Duration), CacheError> {
        const SCRIPT: &str = r#"
            local count = redis.call('INCR', KEYS[1])
            if count == 1 then
                redis.call('PEXPIRE', KEYS[1], ARGV[1])
            end
            return {count, redis.call('PTTL', KEYS[1])}
        "#;

        let mut connection = self.connection.clone();
        let ttl_ms = ttl.as_millis().max(1).min(u64::MAX as u128) as u64;
        let (count, remaining_ms): (u64, i64) = redis::Script::new(SCRIPT).key(key).arg(ttl_ms).invoke_async(&mut connection).await?;
        Ok((count, Duration::from_millis(remaining_ms.max(1) as u64)))
    }
}

#[async_trait]
impl InvitationRepository for RedisCache {
    async fn create_invitation(&self, invitation: &CachedInvitation, code: &str) -> Result<bool, CacheError> {
        if invitation.organization_id <= 0 || invitation.inviter_id <= 0 || invitation.role == crate::storage::database::Role::Owner || invitation.code != code || invitation.code_hash != invitation_code_hash(code) {
            return Ok(false);
        }
        let ttl_ms = invitation.expires_at.signed_duration_since(chrono::Utc::now()).num_milliseconds();
        if ttl_ms <= 0 {
            return Ok(false);
        }
        let data = serde_json::to_vec(invitation)?;
        let id = invitation.id.as_str();
        let data_key = invitation_data_key(invitation.organization_id, id);
        let code_key = invitation_code_hash_key(&invitation.code_hash);
        let email_key = invitation_email_key(invitation.organization_id, &invitation.email);
        let organization_key = invitation_organization_key(invitation.organization_id);
        let mut connection = self.connection.clone();
        let created: i64 = redis::Script::new(CREATE_INVITATION_SCRIPT).key(data_key).key(code_key).key(email_key).key(organization_key).arg(data).arg(format!("{}:{id}", invitation.organization_id)).arg(ttl_ms).arg(id).invoke_async(&mut connection).await?;
        Ok(created == 1)
    }

    async fn find_invitation_by_code(&self, code: &str) -> Result<Option<CachedInvitation>, CacheError> {
        let mut connection = self.connection.clone();
        let code_hash = invitation_code_hash(code);
        let Some(reference): Option<String> = connection.get(invitation_code_hash_key(&code_hash)).await? else {
            return Ok(None);
        };
        let Some((organization_id, id)) = parse_invitation_reference(&reference) else {
            return Ok(None);
        };
        let Some(data): Option<Vec<u8>> = connection.get(invitation_data_key(organization_id, id)).await? else {
            return Ok(None);
        };
        let invitation: CachedInvitation = serde_json::from_slice(&data)?;
        if invitation.code != code {
            let _ = self.revoke_invitation(organization_id, id).await?;
            return Ok(None);
        }
        if invitation.organization_id != organization_id || invitation.id != id || invitation.code_hash != code_hash || invitation.organization_id <= 0 || invitation.inviter_id <= 0 || invitation.role == crate::storage::database::Role::Owner || invitation.expires_at <= chrono::Utc::now() {
            return Ok(None);
        }
        Ok(Some(invitation))
    }

    async fn list_invitations(&self, organization_id: i64) -> Result<Vec<CachedInvitation>, CacheError> {
        const SCRIPT: &str = r#"
            local invitations = {}
            local ids = redis.call('SMEMBERS', KEYS[1])
            local invitation_reference_prefix = ARGV[2] .. ':'
            for _, id in ipairs(ids) do
                local data_key = ARGV[1] .. id
                local value = redis.call('GET', data_key)
                if value then
                    local invitation = cjson.decode(value)
                    local code_key = ARGV[3] .. (invitation.code_hash or '')
                    local expected_reference = invitation_reference_prefix .. id
                    local code_reference = redis.call('GET', code_key)
                    if invitation.code and invitation.code ~= '' and invitation.code_hash and code_reference == expected_reference then
                        table.insert(invitations, value)
                    else
                        redis.call('DEL', data_key)
                        if code_reference == expected_reference then
                            redis.call('DEL', code_key)
                        end
                        redis.call('SREM', KEYS[1], id)
                    end
                else
                    redis.call('SREM', KEYS[1], id)
                end
            end
            return invitations
        "#;
        let mut connection = self.connection.clone();
        let records: Vec<Vec<u8>> = redis::Script::new(SCRIPT).key(invitation_organization_key(organization_id)).arg(invitation_data_prefix(organization_id)).arg(organization_id).arg("organization-invitation:v2:code:").invoke_async(&mut connection).await?;
        let now = chrono::Utc::now();
        let invitations = records.into_iter().map(|record| serde_json::from_slice::<CachedInvitation>(&record)).collect::<Result<Vec<_>, _>>()?;
        let mut active_invitations = Vec::new();
        for invitation in invitations {
            if invitation.organization_id != organization_id || invitation.expires_at <= now {
                continue;
            }
            if invitation.code_hash != invitation_code_hash(&invitation.code) {
                let _ = self.revoke_invitation(organization_id, &invitation.id).await?;
                continue;
            }
            active_invitations.push(invitation);
        }
        let mut invitations = active_invitations;
        invitations.sort_by_key(|invitation| std::cmp::Reverse(invitation.created_at));
        Ok(invitations)
    }

    async fn revoke_invitation(&self, organization_id: i64, id: &str) -> Result<bool, CacheError> {
        const SCRIPT: &str = r#"
            if redis.call('GET', KEYS[1]) ~= ARGV[1] then
                return 0
            end
            if redis.call('EXISTS', KEYS[2]) == 0 then
                return 0
            end
            if redis.call('GET', KEYS[3]) ~= ARGV[1] then
                return 0
            end
            redis.call('DEL', KEYS[1], KEYS[2], KEYS[3])
            redis.call('SREM', KEYS[4], ARGV[2])
            return 1
        "#;
        let mut connection = self.connection.clone();
        let Some(data): Option<Vec<u8>> = connection.get(invitation_data_key(organization_id, id)).await? else {
            return Ok(false);
        };
        let invitation: CachedInvitation = serde_json::from_slice(&data)?;
        if invitation.organization_id != organization_id || invitation.id != id || invitation.expires_at <= chrono::Utc::now() {
            return Ok(false);
        }
        let code_key = invitation_code_hash_key(&invitation.code_hash);
        let email_key = invitation_email_key(organization_id, &invitation.email);
        let invitation_reference = format!("{organization_id}:{id}");
        let revoked: i64 = redis::Script::new(SCRIPT).key(code_key).key(invitation_data_key(organization_id, id)).key(email_key).key(invitation_organization_key(organization_id)).arg(invitation_reference).arg(id).invoke_async(&mut connection).await?;
        Ok(revoked == 1)
    }

    async fn consume_invitation(&self, code: &str, email: &str) -> Result<Option<CachedInvitation>, CacheError> {
        const SCRIPT: &str = r#"
            if redis.call('GET', KEYS[1]) ~= ARGV[1] then
                return nil
            end
            if redis.call('GET', KEYS[3]) ~= ARGV[1] then
                return nil
            end
            local value = redis.call('GET', KEYS[2])
            if not value then
                return nil
            end
            redis.call('DEL', KEYS[1], KEYS[2], KEYS[3])
            redis.call('SREM', KEYS[4], ARGV[2])
            return value
        "#;
        let normalized_email = email.trim().to_ascii_lowercase();
        let code_hash = invitation_code_hash(code);
        let mut connection = self.connection.clone();
        let Some(reference): Option<String> = connection.get(invitation_code_hash_key(&code_hash)).await? else {
            return Ok(None);
        };
        let Some((organization_id, id)) = parse_invitation_reference(&reference) else {
            return Ok(None);
        };
        let Some(record): Option<Vec<u8>> = connection.get(invitation_data_key(organization_id, id)).await? else {
            return Ok(None);
        };
        let invitation: CachedInvitation = serde_json::from_slice(&record)?;
        if invitation.code != code {
            let _ = self.revoke_invitation(organization_id, id).await?;
            return Ok(None);
        }
        if invitation.organization_id != organization_id || invitation.id != id || invitation.organization_id <= 0 || invitation.inviter_id <= 0 || invitation.role == crate::storage::database::Role::Owner || invitation.code_hash != code_hash || invitation.email.trim().to_ascii_lowercase() != normalized_email || invitation.expires_at <= chrono::Utc::now() {
            return Ok(None);
        }
        let data: Option<Vec<u8>> = redis::Script::new(SCRIPT).key(invitation_code_hash_key(&code_hash)).key(invitation_data_key(organization_id, id)).key(invitation_email_key(organization_id, &normalized_email)).key(invitation_organization_key(organization_id)).arg(&reference).arg(id).invoke_async(&mut connection).await?;
        let Some(data) = data else {
            return Ok(None);
        };
        let invitation: CachedInvitation = serde_json::from_slice(&data)?;
        if invitation.organization_id != organization_id || invitation.id != id || invitation.code_hash != code_hash || invitation.code != code || invitation.email.trim().to_ascii_lowercase() != normalized_email || invitation.expires_at <= chrono::Utc::now() {
            return Ok(None);
        }
        Ok(Some(invitation))
    }
}

fn invitation_data_key(organization_id: i64, id: &str) -> String {
    format!("{}{id}", invitation_data_prefix(organization_id))
}

fn invitation_data_prefix(organization_id: i64) -> String {
    format!("organization-invitation:v2:data:{organization_id}:")
}

fn invitation_code_hash_key(code_hash: &str) -> String {
    format!("organization-invitation:v2:code:{code_hash}")
}

fn invitation_email_key(organization_id: i64, email: &str) -> String {
    format!("organization-invitation:v2:email:{organization_id}:{}", digest(&email.trim().to_ascii_lowercase()))
}

fn invitation_organization_key(organization_id: i64) -> String {
    format!("organization-invitation:v2:organization:{organization_id}")
}

fn digest(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}

fn parse_invitation_reference(value: &str) -> Option<(i64, &str)> {
    let (organization_id, id) = value.split_once(':')?;
    Some((organization_id.parse().ok()?, id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_script_indexes_the_invitation_data_key_identifier() {
        assert!(CREATE_INVITATION_SCRIPT.contains("redis.call('SADD', KEYS[4], ARGV[4])"));
    }
}
