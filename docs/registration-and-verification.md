# Registration and verification

## Why registration is currently a function

`src/services/registration.rs` is not a fake implementation. Its `create_organization` function
coordinates real work: it hashes the password, asks the repository to create the organization,
owner, and default profile in one database transaction, then asks the authenticator to establish a
session for the owner. The API handler validates and translates HTTP input and errors; it does not
own that application workflow.

The module is function-based because there is currently one registration use case and its
dependencies are passed in for that operation. `ProfileService`, by comparison, is a shared object
that groups dependencies and several related read operations. Introducing a stateful service
object before registration has more workflows would add construction and wiring without yet
clarifying behavior. When registration grows, a `RegistrationService` would be a sensible place for
the workflows—not a generic service framework or a replacement for `Authenticator` and repository
responsibilities.

## Current model and boundaries

Today, `/api/organizations/create` creates an organization and its initial owner together. The
`organization_members` table stores both login credentials and the organization's membership, and
its globally unique email constraint means one email can currently have only one member record and
therefore belong to one organization. There is no separate user account, pending invitation, email
verification, or organization-verification state. The successful flow signs the owner in
immediately after the database transaction commits.

Keep these concepts distinct when extending the flow:

- **Email verification** establishes control of an email inbox. It does not prove that the person
  may represent an organization.
- **Organization verification** is a product decision about what evidence is enough to recognize
  an organization and who is authorized to act for it. It is not solved by verifying an email.
- **Joining an organization** establishes membership. A future join flow should require an
  authorized invitation or approval and must not trust an organization ID supplied by an
  unauthenticated client.

There is no single, complete organization registry that can validate every organization in every
country. Some jurisdictions publish official company registries or offer APIs, but coverage,
eligibility, access, freshness, and permitted use differ. Before integrating any source, decide
which countries and organization types the product supports and what a positive result means.
Registry lookup can be one signal; it does not by itself prove control of the organization or the
applicant's authority to represent it. A manual review path or other evidence may be needed.

## Suggested direction when the workflows are added

1. Introduce a `RegistrationService` when there are multiple related workflows. Give it explicit
   dependencies (repositories, password hashing, authentication/session creation, and any delivery
   or verification ports). Keep HTTP parsing and response mapping in handlers, database atomicity
   in repositories, and credential/session rules in the auth layer.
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
5. For joining, decide whether the existing one-organization-per-email rule is still the desired
   invariant. If it is, preserve it in the database and test concurrent join attempts; use
   single-use invitations or an explicit approval flow. If it changes, redesign account identity
   and membership constraints together rather than weakening the unique constraint in isolation.
6. Add tests for state transitions, expired/replayed tokens, duplicate/concurrent registration,
   mail or registry failures, and authorization boundaries. Keep rate limits before expensive work
   and ensure failure messages do not reveal account existence.

This is a design note, not a claim that verification or joining is implemented. Before production,
make and document the product/security decisions on signup abuse controls and whether real-world
organization verification is required for the organizations the application serves.