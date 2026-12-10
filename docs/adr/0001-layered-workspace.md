# 0001. Layered Cargo workspace

**Status:** accepted, 2026-12-10.

**Context.** The system will grow to dozens of features (apps, files, network, backup, photos). Lucas asked for clean architecture with single responsibility.

**Decision.** Five crates (`domain`, `application`, `infrastructure`, `api`, `server`), dependencies pointing inward, one module per feature repeated in every layer, one use case per file and one adapter per file. Ports are traits with `async-trait`, used as `Arc<dyn Port>`, to keep the axum state simple.

**Consequences.** The compiler prevents cycles and inversions between layers. The cost is a little wiring code per feature; ponytail limits the rest (no layers or abstractions beyond these). If compilation gets slow, `infrastructure` can be split per feature.
