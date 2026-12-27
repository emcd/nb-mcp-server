## REMOVED Requirements

### Requirement: nb-api public API
**Reason**: Mirror of the upstream crate's surface, carried since the
nb-api extraction. It drifted at both 0.6.0 (plain names replaced the
mandated `_typed` names; `classify` was removed upstream) and 0.6.1
(cross-process lock unmentioned), and maintaining a second normative copy
of upstream's API costs a reconciliation debt on every adapt without
adding disposition value beyond the adapt proposals and changelog.
**Migration**: The normative surface for the manifest's compatible floor
version (`Cargo.lock` pins the exact resolution) is the upstream nb-api
specification set; this repository dispositions surface changes in each
adapt change's proposal and changelog breaking-change notes, against that
floored version as locked.

### Requirement: Standalone dependency boundary
**Reason**: Statement about the upstream crate's own dependency design
(`nb-api` shall not depend on `rmcp`; `schemars` optional), owned
normatively by the upstream repository, not by this consumer.
**Migration**: Upstream nb-api specifications govern its dependency
boundary; this repository observes it only through the published crate.

### Requirement: Configuration
**Reason**: Mirror of the upstream `Config` field list, including dated
rulings owned by the upstream change history.
**Migration**: Upstream nb-api specifications for the version resolved
from the manifest floor and lockfile define `Config`; this repository's
`server-cli` spec governs how its own flags map onto those fields.

### Requirement: Error types
**Reason**: Mirror of the upstream `NbError` variant and parameter-enum
surface, owned normatively by the upstream repository.
**Migration**: Upstream nb-api specifications define the error types;
this repository's `text-first-wire` spec governs how errors are presented
on the MCP wire.

### Requirement: Published dependency workflow
**Reason**: The sole consumer-owned rule in this capability; it belongs
with this server's packaging behavior, not in a mirror of upstream's API.
**Migration**: The rule is relocated verbatim in substance to the
`server-cli` capability as the Published nb-api dependency requirement.
