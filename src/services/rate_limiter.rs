use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::Duration,
};

use axum::http::HeaderValue;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::{
    config::{RateLimitConfig, TrustedProxyNetwork},
    storage::cache::RateLimitRepository,
};

type HmacSha256 = Hmac<Sha256>;

/// Owns rate-limit policy selection, HMAC identifiers, and atomic shared-cache counters.
///
/// Callers select an endpoint policy or an identity-specific request policy; all counters
/// represent requests, not failed password checks. Counters increment immediately and use
/// fixed expiry from their first request. Cache failures are returned to callers, which fail
/// closed with HTTP 503; exceeded limits are returned as HTTP 429 with `Retry-After`.
pub struct RateLimiter {
    counters: Arc<dyn RateLimitRepository>,
    config: RateLimitConfig,
    hmac_key: Vec<u8>,
    trusted_proxies: Vec<TrustedProxyNetwork>,
}

/// IP-based endpoint policies selected when a route is registered.
///
/// Anonymous API routes should choose a policy explicitly so new endpoints are
/// not added without considering their request budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointIpPolicy {
    /// Bounds all login requests from one resolved client IP before body parsing.
    Login,
    /// Bounds shared registration, join, and invitation-creation requests from one resolved IP.
    AccountOnboarding,
    /// Bounds expensive anonymous profile and image reads from one client IP.
    PublicResourceRead,
    /// Bounds anonymous page reads from one client IP.
    PublicPageRead,
}

/// A Redis counter policy that identifies which requests share a budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateLimitPolicy {
    /// All login requests from a client IP.
    LoginIp,
    /// Login requests for one exact email address from one client IP.
    LoginIpAccount,
    /// Account-onboarding requests from a client IP within the shorter window.
    AccountOnboardingIp,
    /// Account-onboarding requests for one exact email address.
    AccountOnboardingEmail,
    /// Account-onboarding requests from a client IP within the 24-hour expiry window.
    AccountOnboardingDailyIp,
    /// Expensive anonymous profile and image reads from a client IP.
    PublicResourceReadIp,
    /// Anonymous page reads from a client IP.
    PublicPageReadIp,
}

impl RateLimitPolicy {
    fn key_name(self) -> &'static str {
        match self {
            Self::LoginIp => "login:ip",
            Self::LoginIpAccount => "login:ip-account",
            Self::AccountOnboardingIp => "account-onboarding:ip-hour",
            Self::AccountOnboardingEmail => "account-onboarding:email-hour",
            Self::AccountOnboardingDailyIp => "account-onboarding:ip-day",
            Self::PublicResourceReadIp => "public:resource-read:ip",
            Self::PublicPageReadIp => "public:page-read:ip",
        }
    }
}

/// Rate-limit failures translated by API and page middleware into HTTP responses.
#[derive(Debug, thiserror::Error)]
pub enum RateLimitError {
    /// Redis could not apply the atomic counter update; callers fail closed.
    #[error("rate limiting infrastructure is unavailable")]
    Unavailable,
    /// The request increment exceeded the configured budget.
    #[error("rate limit exceeded")]
    Exceeded { policy: RateLimitPolicy, retry_after: Duration },
}

impl RateLimiter {
    /// Creates a limiter using the counter repository, configured budgets, and proxy trust policy.
    pub fn new(counters: Arc<dyn RateLimitRepository>, config: RateLimitConfig, hmac_key: String, trusted_proxies: Vec<TrustedProxyNetwork>) -> Self {
        Self { counters, config, hmac_key: hmac_key.into_bytes(), trusted_proxies }
    }

    /// Resolves the client IP, trusting forwarded addresses only from configured proxy peers.
    pub fn client_ip(&self, peer: SocketAddr, forwarded_for: Option<&HeaderValue>) -> IpAddr {
        if !self.trusted_proxies.iter().any(|network| network.contains(peer.ip())) {
            return peer.ip();
        }

        let Some(forwarded_for) = forwarded_for.and_then(|value| value.to_str().ok()) else {
            return peer.ip();
        };

        // Walk from the closest forwarded hop toward the client, ignoring trusted proxies.
        // The first untrusted address is the client even when an attacker supplied earlier
        // entries in the header; the edge proxy must append/overwrite the actual peer address.
        for address in forwarded_for.split(',').rev().map(str::trim) {
            let Ok(address) = address.parse::<IpAddr>() else {
                tracing::warn!("malformed X-Forwarded-For from trusted proxy; using proxy address");
                return peer.ip();
            };
            if !self.trusted_proxies.iter().any(|network| network.contains(address)) {
                return address;
            }
        }

        peer.ip()
    }

    /// Applies the IP policy explicitly selected for an endpoint.
    ///
    /// Each check increments its counter immediately. Redis failures are returned as
    /// `Unavailable` and the caller fails closed with HTTP 503; exceeded budgets return
    /// `Exceeded` and become HTTP 429. Composite endpoint policies are checked separately,
    /// so a successful earlier check remains consumed if a later check rejects the request.
    pub async fn check_endpoint_ip_request(&self, policy: EndpointIpPolicy, ip: IpAddr) -> Result<(), RateLimitError> {
        match policy {
            EndpointIpPolicy::Login => self.check_login_ip_request(ip).await,
            EndpointIpPolicy::AccountOnboarding => self.check_account_onboarding_ip_request(ip).await,
            EndpointIpPolicy::PublicResourceRead => self.check_public_resource_read_request(ip).await,
            EndpointIpPolicy::PublicPageRead => self.check_public_page_read_request(ip).await,
        }
    }

    /// Counts every request from this IP that reaches login IP middleware, before body parsing.
    pub async fn check_login_ip_request(&self, ip: IpAddr) -> Result<(), RateLimitError> {
        self.increment(RateLimitPolicy::LoginIp, &ip.to_string(), self.config.login_ip_limit, self.config.login_ip_window).await
    }

    /// Counts login requests for an email from this IP; it never blocks the email globally.
    pub async fn check_login_ip_account_request(&self, ip: IpAddr, email: &str) -> Result<(), RateLimitError> {
        let email = email.to_lowercase();
        self.increment(RateLimitPolicy::LoginIpAccount, &format!("{ip}\0{email}"), self.config.login_ip_account_limit, self.config.login_ip_account_window).await
    }

    /// Counts the hourly and 24-hour account-onboarding budgets for the resolved source IP.
    pub async fn check_account_onboarding_ip_request(&self, ip: IpAddr) -> Result<(), RateLimitError> {
        self.increment(RateLimitPolicy::AccountOnboardingIp, &ip.to_string(), self.config.account_onboarding_ip_limit, self.config.account_onboarding_ip_window).await?;
        self.increment(RateLimitPolicy::AccountOnboardingDailyIp, &ip.to_string(), self.config.account_onboarding_daily_ip_limit, self.config.account_onboarding_daily_ip_window).await
    }

    /// Counts onboarding requests for the submitted email before password hashing or writes.
    pub async fn check_account_onboarding_email_request(&self, email: &str) -> Result<(), RateLimitError> {
        let email = email.to_lowercase();
        self.increment(RateLimitPolicy::AccountOnboardingEmail, &email, self.config.account_onboarding_email_limit, self.config.account_onboarding_email_window).await?;
        Ok(())
    }

    /// Counts anonymous profile and image reads that can trigger database or object-store work.
    pub async fn check_public_resource_read_request(&self, ip: IpAddr) -> Result<(), RateLimitError> {
        self.increment(RateLimitPolicy::PublicResourceReadIp, &ip.to_string(), self.config.public_read_ip_limit, self.config.public_read_ip_window).await
    }

    /// Counts anonymous page reads from one client IP.
    pub async fn check_public_page_read_request(&self, ip: IpAddr) -> Result<(), RateLimitError> {
        self.increment(RateLimitPolicy::PublicPageReadIp, &ip.to_string(), self.config.public_page_read_ip_limit, self.config.public_page_read_ip_window).await
    }

    async fn increment(&self, policy: RateLimitPolicy, identifier: &str, limit: u64, window: Duration) -> Result<(), RateLimitError> {
        let key = self.key(policy, identifier);
        self.increment_key(&key, limit, window, policy).await.map(|_| ())
    }

    async fn increment_key(&self, key: &str, limit: u64, window: Duration, policy: RateLimitPolicy) -> Result<(u64, Duration), RateLimitError> {
        let (count, retry_after) = self.counters.increment_with_expiry(key, window).await.map_err(|error| {
            tracing::error!(?error, policy = policy.key_name(), "Redis rate-limiter operation failed");
            RateLimitError::Unavailable
        })?;
        tracing::debug!(policy = policy.key_name(), count, "rate-limit counter updated");

        if count > limit {
            tracing::warn!(policy = policy.key_name(), "rate limit rejected request");
            return Err(RateLimitError::Exceeded { policy, retry_after });
        }

        Ok((count, retry_after))
    }

    fn key(&self, policy: RateLimitPolicy, identifier: &str) -> String {
        let mut mac = <HmacSha256 as KeyInit>::new_from_slice(&self.hmac_key).expect("HMAC accepts keys of any length");
        mac.update(policy.key_name().as_bytes());
        mac.update(&[0]);
        mac.update(identifier.as_bytes());
        format!("rate-limit:v1:{}:{}", policy.key_name(), hex::encode(mac.finalize().into_bytes()))
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::HashMap,
        net::SocketAddr,
        sync::{
            Mutex,
            atomic::{AtomicBool, Ordering},
        },
        time::Instant,
    };

    use crate::storage::cache::{CacheError, RateLimitRepository};
    use async_trait::async_trait;

    use super::*;

    #[derive(Default)]
    struct MemoryCache {
        values: Mutex<HashMap<String, (u64, Instant)>>,
        fail: AtomicBool,
    }

    #[async_trait]
    impl RateLimitRepository for MemoryCache {
        async fn increment_with_expiry(&self, key: &str, ttl: Duration) -> Result<(u64, Duration), CacheError> {
            self.check_failure()?;
            let mut values = self.values.lock().unwrap();
            let now = Instant::now();
            let entry = values.entry(key.to_owned()).or_insert((0, now + ttl));
            if entry.1 <= now {
                *entry = (0, now + ttl);
            }
            entry.0 += 1;
            Ok((entry.0, entry.1.saturating_duration_since(now)))
        }
    }

    impl MemoryCache {
        fn check_failure(&self) -> Result<(), CacheError> {
            if self.fail.load(Ordering::Relaxed) { Err(CacheError::Unavailable) } else { Ok(()) }
        }
    }

    fn limiter(cache: Arc<dyn RateLimitRepository>) -> Arc<RateLimiter> {
        Arc::new(RateLimiter::new(
            cache,
            RateLimitConfig {
                login_ip_limit: 100,
                login_ip_window: Duration::from_secs(60),
                login_ip_account_limit: 5,
                login_ip_account_window: Duration::from_secs(300),
                account_onboarding_ip_limit: 5,
                account_onboarding_ip_window: Duration::from_secs(3600),
                account_onboarding_email_limit: 3,
                account_onboarding_email_window: Duration::from_secs(3600),
                account_onboarding_daily_ip_limit: 20,
                account_onboarding_daily_ip_window: Duration::from_secs(86400),
                public_read_ip_limit: 120,
                public_read_ip_window: Duration::from_secs(60),
                public_page_read_ip_limit: 120,
                public_page_read_ip_window: Duration::from_secs(3600),
            },
            "a test hmac secret with enough entropy bytes".to_owned(),
            Vec::new(),
        ))
    }

    #[tokio::test]
    async fn allows_requests_within_limit_and_rejects_the_next_request() {
        let cache = Arc::new(MemoryCache::default());
        let limiter = limiter(cache);

        for _ in 0..5 {
            limiter.check_account_onboarding_ip_request("192.0.2.1".parse().unwrap()).await.unwrap();
        }
        let error = limiter.check_account_onboarding_ip_request("192.0.2.1".parse().unwrap()).await.unwrap_err();

        assert!(matches!(error, RateLimitError::Exceeded { policy: RateLimitPolicy::AccountOnboardingIp, .. }));
    }

    #[tokio::test]
    async fn account_onboarding_email_limit_is_shared_across_ips_and_emails_are_independent() {
        let limiter = limiter(Arc::new(MemoryCache::default()));

        for (ip, email) in [("192.0.2.1", "one@example.com"), ("192.0.2.2", "One@Example.com"), ("192.0.2.3", "ONE@example.com")] {
            limiter.check_account_onboarding_ip_request(ip.parse().unwrap()).await.unwrap();
            limiter.check_account_onboarding_email_request(email).await.unwrap();
        }
        assert!(matches!(limiter.check_account_onboarding_email_request("one@example.com").await, Err(RateLimitError::Exceeded { policy: RateLimitPolicy::AccountOnboardingEmail, .. })));
        limiter.check_account_onboarding_email_request("two@example.com").await.unwrap();
    }

    #[tokio::test]
    async fn onboarding_email_budget_is_shared_across_unicode_case_variants() {
        let config = RateLimitConfig { account_onboarding_email_limit: 1, ..RateLimitConfig::default() };
        let limiter = RateLimiter::new(Arc::new(MemoryCache::default()), config, "a test hmac secret with enough entropy bytes".to_owned(), Vec::new());

        limiter.check_account_onboarding_email_request("Ä@example.com").await.unwrap();

        assert!(matches!(limiter.check_account_onboarding_email_request("ä@example.com").await, Err(RateLimitError::Exceeded { policy: RateLimitPolicy::AccountOnboardingEmail, .. })));
    }

    #[tokio::test]
    async fn login_account_budget_is_scoped_to_the_ip_and_email_pair() {
        let limiter = limiter(Arc::new(MemoryCache::default()));
        let first_ip = "192.0.2.1".parse().unwrap();
        let second_ip = "192.0.2.2".parse().unwrap();

        for email in ["same@example.com", "Same@Example.com", "SAME@example.com", "sAmE@example.com", "same@EXAMPLE.COM"] {
            limiter.check_login_ip_account_request(first_ip, email).await.unwrap();
        }
        assert!(matches!(limiter.check_login_ip_account_request(first_ip, "same@example.com").await, Err(RateLimitError::Exceeded { policy: RateLimitPolicy::LoginIpAccount, .. })));
        limiter.check_login_ip_account_request(second_ip, "same@example.com").await.unwrap();
    }

    #[tokio::test]
    async fn concurrent_requests_cannot_exceed_an_ip_account_limit() {
        let cache = Arc::new(MemoryCache::default());
        let mut limits = limiter(cache.clone());
        Arc::get_mut(&mut limits).unwrap().config.login_ip_account_limit = 5;

        let mut tasks = Vec::new();
        for _ in 0..32 {
            let limiter = limits.clone();
            tasks.push(tokio::spawn(async move { limiter.check_login_ip_account_request("192.0.2.5".parse().unwrap(), "same@example.com").await.is_ok() }));
        }
        let mut accepted = 0;
        for task in tasks {
            accepted += usize::from(task.await.unwrap());
        }

        assert_eq!(accepted, 5);
    }

    #[tokio::test]
    async fn expired_counter_starts_a_new_window() {
        let cache = Arc::new(MemoryCache::default());
        let limiter = Arc::new(RateLimiter::new(
            cache,
            RateLimitConfig {
                login_ip_limit: 1,
                login_ip_window: Duration::from_millis(20),
                login_ip_account_limit: 1,
                login_ip_account_window: Duration::from_millis(20),
                account_onboarding_ip_limit: 1,
                account_onboarding_ip_window: Duration::from_secs(1),
                account_onboarding_email_limit: 1,
                account_onboarding_email_window: Duration::from_secs(1),
                account_onboarding_daily_ip_limit: 1,
                account_onboarding_daily_ip_window: Duration::from_secs(1),
                public_read_ip_limit: 1,
                public_read_ip_window: Duration::from_secs(1),
                public_page_read_ip_limit: 1,
                public_page_read_ip_window: Duration::from_secs(1),
            },
            "a test hmac secret with enough entropy bytes".to_owned(),
            Vec::new(),
        ));

        limiter.check_login_ip_account_request("192.0.2.1".parse().unwrap(), "one@example.com").await.unwrap();
        tokio::time::sleep(Duration::from_millis(30)).await;
        limiter.check_login_ip_account_request("192.0.2.1".parse().unwrap(), "one@example.com").await.unwrap();
    }

    #[tokio::test]
    async fn redis_failures_are_distinguishable_from_rejections() {
        let cache = Arc::new(MemoryCache::default());
        cache.fail.store(true, Ordering::Relaxed);
        let limiter = limiter(cache);

        assert!(matches!(limiter.check_account_onboarding_ip_request("192.0.2.1".parse().unwrap()).await, Err(RateLimitError::Unavailable)));
    }

    #[tokio::test]
    async fn endpoint_policy_dispatches_public_reads_to_their_shared_budget() {
        let config = RateLimitConfig { public_read_ip_limit: 1, ..RateLimitConfig::default() };
        let limiter = RateLimiter::new(Arc::new(MemoryCache::default()), config, "a test hmac secret with enough entropy bytes".to_owned(), Vec::new());
        let ip = "192.0.2.9".parse().unwrap();

        limiter.check_endpoint_ip_request(EndpointIpPolicy::PublicResourceRead, ip).await.unwrap();

        assert!(matches!(limiter.check_endpoint_ip_request(EndpointIpPolicy::PublicResourceRead, ip).await, Err(RateLimitError::Exceeded { policy: RateLimitPolicy::PublicResourceReadIp, .. })));
    }

    #[tokio::test]
    async fn public_page_reads_use_a_separate_budget_from_onboarding_requests() {
        let config = RateLimitConfig { public_page_read_ip_limit: 2, account_onboarding_ip_limit: 5, ..RateLimitConfig::default() };
        let limiter = RateLimiter::new(Arc::new(MemoryCache::default()), config, "a test hmac secret with enough entropy bytes".to_owned(), Vec::new());
        let ip = "192.0.2.9".parse().unwrap();

        for _ in 0..2 {
            limiter.check_endpoint_ip_request(EndpointIpPolicy::PublicPageRead, ip).await.unwrap();
        }
        assert!(matches!(limiter.check_endpoint_ip_request(EndpointIpPolicy::PublicPageRead, ip).await, Err(RateLimitError::Exceeded { policy: RateLimitPolicy::PublicPageReadIp, .. })));

        for _ in 0..5 {
            limiter.check_endpoint_ip_request(EndpointIpPolicy::AccountOnboarding, ip).await.unwrap();
        }
        assert!(matches!(limiter.check_endpoint_ip_request(EndpointIpPolicy::AccountOnboarding, ip).await, Err(RateLimitError::Exceeded { policy: RateLimitPolicy::AccountOnboardingIp, .. })));
    }

    #[tokio::test]
    async fn login_and_account_onboarding_use_independent_counter_namespaces() {
        let limiter = limiter(Arc::new(MemoryCache::default()));

        for _ in 0..4 {
            limiter.check_login_ip_request("192.0.2.1".parse().unwrap()).await.unwrap();
        }
        limiter.check_account_onboarding_ip_request("192.0.2.1".parse().unwrap()).await.unwrap();
    }

    #[tokio::test]
    async fn account_onboarding_daily_ip_budget_is_independent_of_the_hourly_budget() {
        let config = RateLimitConfig { account_onboarding_ip_limit: 100, account_onboarding_email_limit: 100, account_onboarding_daily_ip_limit: 2, ..RateLimitConfig::default() };
        let limiter = Arc::new(RateLimiter::new(Arc::new(MemoryCache::default()), config, "a test hmac secret with enough entropy bytes".to_owned(), Vec::new()));
        let ip = "192.0.2.8".parse().unwrap();

        limiter.check_account_onboarding_ip_request(ip).await.unwrap();
        limiter.check_account_onboarding_ip_request(ip).await.unwrap();
        assert!(matches!(limiter.check_account_onboarding_ip_request(ip).await, Err(RateLimitError::Exceeded { policy: RateLimitPolicy::AccountOnboardingDailyIp, .. })));
    }

    #[tokio::test]
    async fn concurrent_login_requests_cannot_exceed_the_ip_account_limit() {
        let limiter = limiter(Arc::new(MemoryCache::default()));
        let mut tasks = Vec::new();

        for _ in 0..32 {
            let limiter = limiter.clone();
            tasks.push(tokio::spawn(async move { limiter.check_login_ip_account_request("192.0.2.5".parse().unwrap(), "same@example.com").await.is_ok() }));
        }

        let mut accepted = 0;
        for task in tasks {
            accepted += usize::from(task.await.unwrap());
        }
        assert_eq!(accepted, 5);
    }

    #[test]
    fn account_keys_do_not_contain_raw_email_addresses() {
        let limiter = limiter(Arc::new(MemoryCache::default()));
        let key = limiter.key(RateLimitPolicy::LoginIpAccount, "192.0.2.1\0private@example.com");

        assert!(key.starts_with("rate-limit:v1:login:ip-account:"));
        assert!(!key.contains("private@example.com"));
    }

    #[test]
    fn account_onboarding_counters_use_the_current_namespace() {
        let limiter = limiter(Arc::new(MemoryCache::default()));
        let policies = [(RateLimitPolicy::AccountOnboardingIp, "account-onboarding:ip-hour"), (RateLimitPolicy::AccountOnboardingEmail, "account-onboarding:email-hour"), (RateLimitPolicy::AccountOnboardingDailyIp, "account-onboarding:ip-day")];

        for (policy, name) in policies {
            let key = limiter.key(policy, "192.0.2.1");
            assert!(key.starts_with(&format!("rate-limit:v1:{name}:")));
        }
    }

    #[test]
    fn forwarded_ips_are_used_only_for_trusted_proxy_peers() {
        let limiter = RateLimiter::new(
            Arc::new(MemoryCache::default()),
            RateLimitConfig {
                login_ip_limit: 1,
                login_ip_window: Duration::from_secs(1),
                login_ip_account_limit: 1,
                login_ip_account_window: Duration::from_secs(1),
                account_onboarding_ip_limit: 1,
                account_onboarding_ip_window: Duration::from_secs(1),
                account_onboarding_email_limit: 1,
                account_onboarding_email_window: Duration::from_secs(1),
                account_onboarding_daily_ip_limit: 1,
                account_onboarding_daily_ip_window: Duration::from_secs(1),
                public_read_ip_limit: 1,
                public_read_ip_window: Duration::from_secs(1),
                public_page_read_ip_limit: 1,
                public_page_read_ip_window: Duration::from_secs(1),
            },
            "a test hmac secret with enough entropy bytes".to_owned(),
            vec!["10.0.0.0/8".parse().unwrap()],
        );
        let header = HeaderValue::from_static("203.0.113.8, 10.1.2.3");

        assert_eq!(limiter.client_ip("10.1.2.3:443".parse::<SocketAddr>().unwrap(), Some(&header)), "203.0.113.8".parse::<IpAddr>().unwrap());
        assert_eq!(limiter.client_ip("198.51.100.4:443".parse().unwrap(), Some(&header)), "198.51.100.4".parse::<IpAddr>().unwrap());
    }
}
