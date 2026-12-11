# Registration and verification

## Registration service and invitation flow

`src/services/registration.rs` contains the `RegistrationService`. Its `register_organization`
workflow hashes the password, asks the repository to register the organization, owner, and default
profile in one database transaction, then establishes the owner's session. Its
`join_organization` workflow validates and atomically consumes a Redis invitation before creating
the invited member and starting the existing authentication flow. HTTP parsing and response mapping
stay in route handlers; database operations remain in repositories.

## Naming and routes

- **Registration** registers a new organization together with its initial owner and default profile, then signs that owner in. The page is `/registration`, and the API endpoint is `/api/organizations/registration`.
- **Login** authenticates a member account that already exists for an organization.
- **Join** creates a member account at an existing organization by consuming that organization's invitation and code.

Use these terms in route, service, repository, request, and error names. Keep the organization-registration transaction atomic even though its repository contract is separate from the member, organization, and profile repositories.

## Current model and boundaries

Today, `/api/organizations/registration` registers an organization and its initial owner together. The
`organization_members` table stores both login credentials and the organization's membership, and
its globally unique email constraint means one email can currently have only one member record and
therefore belong to one organization. Pending invitations are stored only in Redis, under a hash of
the invitation code, with an expiration TTL controlled by `INVITATION_TTL_SECONDS` (900 seconds by
default). The join page at `/join` asks for the invited email and code manually; it normalizes the
email, checks it against the invitation, and consumes the invitation once. Invitation records are
not persisted in PostgreSQL. There is no email-verification or organization-verification state. The
organization-registration flow signs the owner in after its database transaction commits.

Keep these concepts distinct when extending the flow:

- **Email verification** establishes control of an email inbox. It does not prove that the person
  may represent an organization.
- **Organization verification** is a product decision about what evidence is enough to recognize
  an organization and who is authorized to act for it. It is not solved by verifying an email.
- **Joining an organization** establishes membership. The current flow requires an authorized,
  short-lived, single-use invitation and never trusts an organization ID or role supplied by the
  unauthenticated client.

There is no single, complete organization registry that can validate every organization in every
country. Some jurisdictions publish official company registries or offer APIs, but coverage,
eligibility, access, freshness, and permitted use differ. Before integrating any source, decide
which countries and organization types the product supports and what a positive result means.
Registry lookup can be one signal; it does not by itself prove control of the organization or the
applicant's authority to represent it. A manual review path or other evidence may be needed.

## Future verification decisions and extension points

1. Keep the existing `RegistrationService` focused on registration workflows, with explicit
   dependencies for repositories, password hashing, and session establishment. Keep HTTP
   parsing and response mapping in handlers, database atomicity in repositories, and
   credential/session rules in the auth layer.
2. Define explicit registration and verification states before changing persistence. Keep email
   verification separate from organization review so policy can allow, for example, a verified
   owner to sign in while limiting organization capabilities pending review. Decide which actions
   each state permits and how rejection, expiry, resend, and recovery work.
3. For email verification, issue a cryptographically random, single-use, expiring token; persist
   only a token hash and consume it atomically. Rate-limit issuance and attempts, avoid disclosing
   whether an address is already registered, and do not treat successful email delivery as
   verification. Consider a transactional outbox so committing a pending registration and queuing
   its email cannot silently diverge.
4. For organization review, define acceptable evidence and supported jurisdictions first. Possible
   signals include an official registry record, a domain-controlled email, submitted documents, or
   manual review; each has limits and should not be treated as interchangeable proof. Keep external
   registry checks behind a narrow adapter and account for outages, stale data, and human review
   rather than making an unverified third-party API an implicit source of truth.
5. For joining, retain the existing one-organization-per-email invariant unless account identity
   and membership constraints are deliberately redesigned together. The current invitation code
   is single-use, hash-looked-up in Redis, and restored with only its remaining lifetime if member
   creation fails.
6. Add tests for state transitions, expired/replayed tokens, duplicate/concurrent registration,
   mail or registry failures, and authorization boundaries. Keep rate limits before expensive work
   and ensure failure messages do not reveal account existence.

Email verification and organization verification remain unimplemented. Before production, make and
document the product/security decisions on registration and join abuse controls and whether
real-world organization verification is required for the organizations the application serves.