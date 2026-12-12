# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.14](https://github.com/spanlane/oxidase/compare/oxidase-floating-ui-v0.4.13...oxidase-floating-ui-v0.4.14) - 2026-12-12

### Added

- *(oxidase)* add window focus/resize observers, computed overflow, non-passive touchmove, and root boundary clipping

## [0.4.13](https://github.com/spanlane/oxidase/compare/oxidase-floating-ui-v0.4.12...oxidase-floating-ui-v0.4.13) - 2026-12-12

### Fixed

- *(oxidase)* relax optional blitz-* range to >=0.3.0-beta.6, <=0.3.0-beta.7 and untrack Cargo.lock

## [0.4.12](https://github.com/spanlane/oxidase/compare/oxidase-floating-ui-v0.4.11...oxidase-floating-ui-v0.4.12) - 2026-12-11

### Added

- *(oxidase)* migrate native measurement probes from resolve_layout_for_measurement to resolve_at_frame_time (#1831, #1866)

### Other

- *(oxidase)* bump blitz deps to 0.3.0-beta.7 and pin spanlane-main-v0.3.14 + stylo dogfood.1
- migrate metadata, blitz patches, and workflows from techton to spanlane
- *(readme)* align unified Web/Blitz runtime positioning and remove internal oxidase-native-runner
