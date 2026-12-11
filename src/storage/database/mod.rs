//! Database abstraction layer.
mod mapping;
pub mod postgres;
pub mod repositories;

pub use repositories::{
    DatabaseError,
    graph::{GraphRepository, NewPosition, NewPositionConnection, NewPositionStatus, PositionStatus},
    member::{CreateMemberError, Member, MemberCredentials, MemberManagementOutcome, MemberRepository, MemberWithOrganization, NewMember, Role},
    organization::{NewOrganization, Organization, OrganizationRegistrationError, OrganizationRepository},
    profile::{Image, ImageType, Link, NewImage, NewLink, NewProfile, Profile, ProfileRepository, UpdateProfile},
    registration::OrganizationRegistrationRepository,
};
