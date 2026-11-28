# Registration and verification

## Registration workflows

`src/services/registration.rs` is not a fake implementation. Its `create_organization` function
coordinates real work: it hashes the password, asks the repository to create the organization,
owner, and default profile in one database transaction, then asks the authenticator to establish a
session for the owner. The API handler validates and translates HTTP input and errors; it does not
own that application workflow.

The organization-creation flow remains a function because its dependencies are passed in for that
single operation. `RegistrationService` now owns the related invitation workflows: organization-
scoped member listing, owner/admin invitation management, and invitation-based member signup. It
does not replace `Authenticator` or repository responsibilities and is not a generic service
framework.

## Current model and boundaries

`/api/organizations/create` creates an organization and its initial owner together. The
`organization_members` table stores both login credentials and the organization's membership, and
its globally unique email constraint means one email can currently have only one member record and
therefore belong to one organization. Owners and admins can create seven-day invitation codes for
an email address; Redis stores the retrievable code and organization/email binding so managers can
view pending codes again. `/join` requires that same email, a valid code, and a password, then
creates a `member` and signs them in. Codes are high-entropy, indexed per organization, and removed
after successful account creation; IP, email, and issuer rate limits apply.

There is no email sender or inbox verification. Possessing the email text and code does not prove
control of the inbox, so codes must be shared through a trusted channel. Pending invitations live
in Redis and are lost if Redis loses its data. PostgreSQL's unique email constraint prevents
concurrent redemption from creating duplicate accounts; if Redis cleanup fails after a successful
database insert, the stale code cannot create another account because the address is now taken.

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

## Boundaries and future work

1. Define explicit registration and verification states before adding email delivery or
   organization review. Keep email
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
5. The current join flow preserves the one-organization-per-email invariant and tests concurrent
   redemption. If multi-organization accounts are introduced later, redesign account identity and
   membership constraints together rather than weakening the unique constraint in isolation.
6. Continue testing state transitions, expired/replayed invitations, duplicate/concurrent registration,
   mail or registry failures, and authorization boundaries. Keep rate limits before expensive work
   and ensure failure messages do not reveal account existence.

Email verification, email delivery, public join requests, member removal, role changes, ownership
transfer, and general permissions remain out of scope. Before production, make and document the
product/security decisions on signup abuse controls and whether real-world organization
verification is required for the organizations the application serves.