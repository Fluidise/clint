# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-05

### 🚀 Features

- [**breaking**] add warning severity level and configurable temporary commits ([#69](https://github.com/Fluidise/clint/pull/69)) ([b6faa29](https://github.com/Fluidise/clint/commit/b6faa294e7ddb8cd66fc4c724788559e0141def3))
- add opt-in Git comment and scissors stripping ([#73](https://github.com/Fluidise/clint/pull/73)) ([be37a7b](https://github.com/Fluidise/clint/commit/be37a7b6fd929f108faadae9233bdd35183b8d85))
- add literal ignore-prefixes exemption and pattern-list bounds ([#77](https://github.com/Fluidise/clint/pull/77)) ([36f8883](https://github.com/Fluidise/clint/commit/36f8883149548cad62e0249df215a9556e8093a5))
- add 9 configurable textual policy rules ([#81](https://github.com/Fluidise/clint/pull/81)) ([5296ea5](https://github.com/Fluidise/clint/commit/5296ea5796df8d95f951a108caec2936608f1bcf))
- **distribution:** unblock v0.2.0 releases, SLSA attestations, crates.io OIDC and Homebrew PR ([#86](https://github.com/Fluidise/clint/pull/86)) ([54fe68d](https://github.com/Fluidise/clint/commit/54fe68d7ba0bfea88dc10dd2822a8bc73e716bc8))

### 🐛 Bug Fixes

- **deps:** update rust crate toml to v1.2.0 ([#49](https://github.com/Fluidise/clint/pull/49)) ([a9528d0](https://github.com/Fluidise/clint/commit/a9528d00c117d02e48687ba6d2d5294c8155b345))
- **deps:** update rust crate toml to v1.2.1 ([#54](https://github.com/Fluidise/clint/pull/54)) ([cf527bc](https://github.com/Fluidise/clint/commit/cf527bcad421c06c0d663cc95644365f28a27b16))
- **ci:** pin dtolnay/rust-toolchain to v1 and activate renovate.json5 ([#55](https://github.com/Fluidise/clint/pull/55)) ([53135cb](https://github.com/Fluidise/clint/commit/53135cb403d4b66d38696912cbb6452b20b6fdfb))
- **ci:** use build-mode none for rust codeql extraction ([#59](https://github.com/Fluidise/clint/pull/59)) ([633a895](https://github.com/Fluidise/clint/commit/633a895c3f199f86c7f8d0e48a5d94b4e58bc837))
- resolve worktree hooks directory and leading whitespace lines ([#84](https://github.com/Fluidise/clint/pull/84)) ([67ed3e4](https://github.com/Fluidise/clint/commit/67ed3e4c373e698f101fece9f5e07b1a14d7dd3c))
- **deps:** update dependency @commitlint/cli to v21.3.0 ([#85](https://github.com/Fluidise/clint/pull/85)) ([3181874](https://github.com/Fluidise/clint/commit/3181874ca9a5ca1efe3197f9332f33fbf2cbd285))

### ⚙️ Miscellaneous Tasks

- **deps:** update node.js to 88e4807 ([#42](https://github.com/Fluidise/clint/pull/42)) ([857e802](https://github.com/Fluidise/clint/commit/857e802d515b9996ae3100726598614870416be4))
- **deps:** update rust:1.99.1-slim-bookworm docker digest to 61e86ba ([#43](https://github.com/Fluidise/clint/pull/43)) ([3152f2d](https://github.com/Fluidise/clint/commit/3152f2d693f2059f56c0d3d5f2b78a80681232c3))
- **deps:** update rust:1.99.1-slim-bookworm docker digest to 24707e7 ([#44](https://github.com/Fluidise/clint/pull/44)) ([e006ab4](https://github.com/Fluidise/clint/commit/e006ab4769ae28e31c1148b3376168cf86b6a3e5))
- **deps:** update node.js to v26.13.0 ([#45](https://github.com/Fluidise/clint/pull/45)) ([6220f16](https://github.com/Fluidise/clint/commit/6220f166457522712c34f421f0968c4b461da2e9))
- **deps:** update dependency wrapt to v2.5.2 ([#46](https://github.com/Fluidise/clint/pull/46)) ([bb787b1](https://github.com/Fluidise/clint/commit/bb787b1e19c64e6636f25d2fca73e984e5db8472))
- **deps:** update dependency deprecated to v3.0.1 ([#47](https://github.com/Fluidise/clint/pull/47)) ([46fdba6](https://github.com/Fluidise/clint/commit/46fdba69d95a94fdd568579a15b4c12d65246fcf))
- **deps:** update rust:1.99.1-slim-bookworm docker digest to ed2c95c ([#48](https://github.com/Fluidise/clint/pull/48)) ([50bc933](https://github.com/Fluidise/clint/commit/50bc933ae39f77f99469027e9702305d731f7308))
- **deps:** update node.js to 26f1bff ([#50](https://github.com/Fluidise/clint/pull/50)) ([da8b536](https://github.com/Fluidise/clint/commit/da8b536cb4ae1989032f4c435b760e0b5d1db2fb))
- **deps:** update node.js to add5c17 ([#51](https://github.com/Fluidise/clint/pull/51)) ([f7ae4d5](https://github.com/Fluidise/clint/commit/f7ae4d5d0b92e4a21f26ecc675cc40b725692cf1))
- **deps:** update rust:1.99.1-slim-bookworm docker digest to f2c004e ([#52](https://github.com/Fluidise/clint/pull/52)) ([cc06726](https://github.com/Fluidise/clint/commit/cc06726c8f33fa4026c8a71074191dbd75ac5774))
- **deps:** pin rust crate proptest to =1.12.0 ([#57](https://github.com/Fluidise/clint/pull/57)) ([f6f9eeb](https://github.com/Fluidise/clint/commit/f6f9eeb40a87f33b46e8c9c230d96132d89b4812))
- **deps:** update rust docker tag to v1.100.1 ([#64](https://github.com/Fluidise/clint/pull/64)) ([6a4fd28](https://github.com/Fluidise/clint/commit/6a4fd28df87d83be178ee2218ec9458410d9bce3))
- **deps:** update node.js to v26.14.0 ([#63](https://github.com/Fluidise/clint/pull/63)) ([ee0c055](https://github.com/Fluidise/clint/commit/ee0c05571c3629a12f579eb23b2d7c37b273d43a))
- **deps:** update dependency charset-normalizer to v3.5.3 ([#71](https://github.com/Fluidise/clint/pull/71)) ([9b35934](https://github.com/Fluidise/clint/commit/9b35934269e9f44a4d0aeed7c263c1bef49a8141))
- **deps:** update dependency pyyaml to v6.0.4 ([#72](https://github.com/Fluidise/clint/pull/72)) ([3993715](https://github.com/Fluidise/clint/commit/3993715d571d5df444c29b1fda2a7ce8bea79000))
- **deps:** update dependency tomlkit to v0.15.3 ([#75](https://github.com/Fluidise/clint/pull/75)) ([d99eeb7](https://github.com/Fluidise/clint/commit/d99eeb78b074404fe8df55466332672b6a41f52e))
- **deps:** update dependency wcwidth to v0.9.6 ([#76](https://github.com/Fluidise/clint/pull/76)) ([ba14e5d](https://github.com/Fluidise/clint/commit/ba14e5d86a0afd7fa63e39d01750c7ee98ad4845))
- **deps:** update dependency argcomplete to v3.8.0 ([#80](https://github.com/Fluidise/clint/pull/80)) ([2c736a1](https://github.com/Fluidise/clint/commit/2c736a1d99f39f0c4cf9b44eaea864e95c0c2422))
- **deps:** update rust crate toml to v1.2.3 ([#79](https://github.com/Fluidise/clint/pull/79)) ([9934ea5](https://github.com/Fluidise/clint/commit/9934ea5411608300101de2b6eb8f86b6ec856558))
- **deps:** update dependency commitizen to v4.20.1 ([#82](https://github.com/Fluidise/clint/pull/82)) ([c8fe705](https://github.com/Fluidise/clint/commit/c8fe705c10a0e919817202c06f28ad4c55a20b8f))
- **deps:** update dependency packaging to v26.4 ([#83](https://github.com/Fluidise/clint/pull/83)) ([44e168c](https://github.com/Fluidise/clint/commit/44e168c421e129ed2a1b7756c34a551d029895ae))

### 📚 Documentation

- **changelog:** adopt official git-cliff format and add CHANGELOG.md ([#38](https://github.com/Fluidise/clint/pull/38)) ([f1f07b3](https://github.com/Fluidise/clint/commit/f1f07b383a239ce18d26928fd21c56f8210c4b07))
- **changelog:** align git-cliff formatting and emojis with relay ([#39](https://github.com/Fluidise/clint/pull/39)) ([030114e](https://github.com/Fluidise/clint/commit/030114eca16b663bbd97d68574215ab9687b31d9))
- **changelog:** include contributors section in cliff template to trigger release avatars ([#40](https://github.com/Fluidise/clint/pull/40)) ([f419cd0](https://github.com/Fluidise/clint/commit/f419cd055450173c52b3735f879d242001d38d07))
- **changelog:** remove redundant text contributors section from cliff template ([#41](https://github.com/Fluidise/clint/pull/41)) ([dcf435f](https://github.com/Fluidise/clint/commit/dcf435ff03860ad14fedefa7607db78a78885a0d))
- update painterly readme banner ([#53](https://github.com/Fluidise/clint/pull/53)) ([78cbe52](https://github.com/Fluidise/clint/commit/78cbe522dd5aa24c49822b468d7d77aadaab0b0d))

### 👷 Continuous Integration

- **security:** integrate targeted codeql analysis and document sast strategy ([#58](https://github.com/Fluidise/clint/pull/58)) ([f62e839](https://github.com/Fluidise/clint/commit/f62e8390ac191610c7b7c48476fc3c16123b88cd))
- **actions:** pin orhun/git-cliff-action action to a9a9552 ([#56](https://github.com/Fluidise/clint/pull/56)) ([2c1643b](https://github.com/Fluidise/clint/commit/2c1643b662739c30651f62a67baa630ac1917bc1))
- integrate codecov for continuous code coverage reporting ([#60](https://github.com/Fluidise/clint/pull/60)) ([69389c3](https://github.com/Fluidise/clint/commit/69389c39b69a6e83122d81c77e432220e1da6934))
- **actions:** update github actions ([#61](https://github.com/Fluidise/clint/pull/61)) ([a8c1e7c](https://github.com/Fluidise/clint/commit/a8c1e7c5d61fd76fc4d18f7bd7ed005089e9e4b3))
- **actions:** update github actions ([#62](https://github.com/Fluidise/clint/pull/62)) ([a7b6c2d](https://github.com/Fluidise/clint/commit/a7b6c2d39909500ddf757e9899790d43fd5c834b))
- **actions:** update github actions ([#65](https://github.com/Fluidise/clint/pull/65)) ([cf2c155](https://github.com/Fluidise/clint/commit/cf2c155f7d7592317bf4522561c094ef98c74dd0))
- **audit:** harden Rust lints and add dependency and script audits ([#70](https://github.com/Fluidise/clint/pull/70)) ([9946438](https://github.com/Fluidise/clint/commit/99464383cf5074d5ffc0cf85ce84173cded7211f))


## [0.1.0] - 2026-10-25

### 🚀 Features

- implement agent-first commit message linting ([d18ac3e](https://github.com/Fluidise/clint/commit/d18ac3e890310cc170904fdcefc306c391757366))
- [**breaking**] require explicit policy selection ([#15](https://github.com/Fluidise/clint/pull/15)) ([1159384](https://github.com/Fluidise/clint/commit/115938408cdd990d89a020e5dfd076a8f5c08064))

### 🐛 Bug Fixes

- **ci:** skip auto-assigning bot and app authors ([#36](https://github.com/Fluidise/clint/pull/36)) ([2d638e5](https://github.com/Fluidise/clint/commit/2d638e5ccf7917bddd9578a71df2019ebbcc8b6a))

### ⚙️ Miscellaneous Tasks

- initialize github governance, direct delivery policy, and dogfooding hooks ([97d9118](https://github.com/Fluidise/clint/commit/97d911848d536954e0fa643f8c45b2e8893d6b53))
- configure declarative rust lints and release profile optimizations ([#2](https://github.com/Fluidise/clint/pull/2)) ([8631612](https://github.com/Fluidise/clint/commit/8631612a5d99bd980f5c0670f9d7845539bd021c))
- upgrade Rust toolchain and MSRV to 1.99.1 ([#8](https://github.com/Fluidise/clint/pull/8)) ([6a00c1b](https://github.com/Fluidise/clint/commit/6a00c1b4e50b200e9e9662d88a42a6adeefe9c7e))
- modernize quality checks, property testing, coverage and release automation ([#21](https://github.com/Fluidise/clint/pull/21)) ([02bea61](https://github.com/Fluidise/clint/commit/02bea616b186bc90f6296ce4e38eaaa4bcf46dce))
- **deps:** update dependency python to 3.15 ([#24](https://github.com/Fluidise/clint/pull/24)) ([cb49f2f](https://github.com/Fluidise/clint/commit/cb49f2fabd07a28e657a20bf525349695c08e8c5))
- **deps:** update actions/checkout action to v7 ([#29](https://github.com/Fluidise/clint/pull/29)) ([a7cc6f3](https://github.com/Fluidise/clint/commit/a7cc6f355fb57327ff18dc27cacb60946ca6e549))
- **deps:** update node.js to v26.12.1 ([#28](https://github.com/Fluidise/clint/pull/28)) ([85386c1](https://github.com/Fluidise/clint/commit/85386c1e15ad0fdc25133d7e2aa4347eb271e138))
- **deps:** update dependency wcwidth to v0.9.4 ([#30](https://github.com/Fluidise/clint/pull/30)) ([fd313ff](https://github.com/Fluidise/clint/commit/fd313ff38991255551052d28d5f505b28d633afc))
- **deps:** update actions/setup-python action to v7 ([#31](https://github.com/Fluidise/clint/pull/31)) ([a340798](https://github.com/Fluidise/clint/commit/a3407987ad13ffeff7018a89b076a13c9add97ce))
- **deps:** update dependency deprecated to v3 ([#32](https://github.com/Fluidise/clint/pull/32)) ([fce6e3c](https://github.com/Fluidise/clint/commit/fce6e3c075d321acb9132a91406d74ae000d9b29))
- **deps:** update github artifact actions ([#33](https://github.com/Fluidise/clint/pull/33)) ([b3f3cc0](https://github.com/Fluidise/clint/commit/b3f3cc0da38e96f8113ad7cf5b304dfafc073573))
- prepare unsigned 0.1.0 release ([#27](https://github.com/Fluidise/clint/pull/27)) ([9939ae3](https://github.com/Fluidise/clint/commit/9939ae33d2a253b2db1a9bb0434c925521262b9e))
- **deps:** update actions/checkout action to v7 ([#34](https://github.com/Fluidise/clint/pull/34)) ([9ca8764](https://github.com/Fluidise/clint/commit/9ca8764eb1b685cb42fb98df43878f455f9e699c))
- **deps:** update actions/setup-python action to v7 ([#35](https://github.com/Fluidise/clint/pull/35)) ([e700754](https://github.com/Fluidise/clint/commit/e7007544cac2251301bf3db2d16215d93afe79c4))
- **distribution:** authorize public distribution and finalize 0.1.0 runtime review ([#37](https://github.com/Fluidise/clint/pull/37)) ([93766c6](https://github.com/Fluidise/clint/commit/93766c607b105033bfe5aa26fd8795b93ad338e8))

### ⚡ Performance

- validate commit messages without a per-line index ([#12](https://github.com/Fluidise/clint/pull/12)) ([9e108cb](https://github.com/Fluidise/clint/commit/9e108cbe35c99f948361d606f404ac1bffcdadbe))
- **hooks:** avoid redundant Git root discovery ([#14](https://github.com/Fluidise/clint/pull/14)) ([17e8aca](https://github.com/Fluidise/clint/commit/17e8aca8a6b5b4b0db4a6e56f3f0c99d56511a4e))
- **hooks:** avoid redundant Git root discovery ([#14](https://github.com/Fluidise/clint/pull/14)) ([5861192](https://github.com/Fluidise/clint/commit/586119283e978899278a593bc1ff81f77971b2bd))
- optimize ReDoS scanning, JSON output streaming and input buffering ([#17](https://github.com/Fluidise/clint/pull/17)) ([888b5a5](https://github.com/Fluidise/clint/commit/888b5a5b98d938b7eb5ddab889359eee9aa2339c))
- eliminate startup allocations, optimize stdin buffering and json fast-path ([#20](https://github.com/Fluidise/clint/pull/20)) ([6e0f3cd](https://github.com/Fluidise/clint/commit/6e0f3cddbf88cd6824f7b53f9ab385f13ccb0dcf))

### 🔄 Refactor

- rename project to fluidise-clint ([0b9ea22](https://github.com/Fluidise/clint/commit/0b9ea22f94fb962188e3046642898d44e1f7591e))

### 📚 Documentation

- add comprehensive project README ([65f704b](https://github.com/Fluidise/clint/commit/65f704b0a13478e6d152565d7d0403042590f111))
- update GitHub repository references to Fluidise/clint ([405133d](https://github.com/Fluidise/clint/commit/405133dbe2b99d4185c4f93fde3e4c087c22c8d6))
- expand comprehensive bun-style benchmark suite across 5 industry linters ([#5](https://github.com/Fluidise/clint/pull/5)) ([5c7c5bf](https://github.com/Fluidise/clint/commit/5c7c5bfe26ee879e1fa8a71cc8d5d3146ef2398b))
- center README header and style badges with banner palette ([#6](https://github.com/Fluidise/clint/pull/6)) ([d999408](https://github.com/Fluidise/clint/commit/d999408a2536fe3edb19a20ecfea9428535c52cb))
- record ADR 0001 on competitor feature gaps and evolution tracks ([#7](https://github.com/Fluidise/clint/pull/7)) ([a03f43c](https://github.com/Fluidise/clint/commit/a03f43c9dced3041164df1800f969d4a6436320f))
- update README benchmarks with zero-allocation lazy stream results ([#16](https://github.com/Fluidise/clint/pull/16)) ([53db2fb](https://github.com/Fluidise/clint/commit/53db2fb05c3ba92c6f8c935af372977fe074f09b))
- update README benchmarks with latest engine and throughput gains ([#18](https://github.com/Fluidise/clint/pull/18)) ([84f77de](https://github.com/Fluidise/clint/commit/84f77dea947839da8ca70c0d47dda68bbfcb9c80))

### 🧪 Testing

- validate benchmark correctness and comparison contracts ([#19](https://github.com/Fluidise/clint/pull/19)) ([d0940c1](https://github.com/Fluidise/clint/commit/d0940c1e7bfb04fde7e6561beba9691da6a8660d))

### 👷 Continuous Integration

- add GitHub Actions workflow and update gitignore ([40c4df6](https://github.com/Fluidise/clint/commit/40c4df6024bbdb97fc537894ce7b63fc8b860649))
- configure automated PR author assignment and conventional labels triage ([#3](https://github.com/Fluidise/clint/pull/3)) ([f8e4911](https://github.com/Fluidise/clint/commit/f8e49114dad6b8b4ac0971a0c7101a1087ba4ac9))
- optimize pipeline efficiency and add multi-os test matrix ([#4](https://github.com/Fluidise/clint/pull/4)) ([c5dc3fb](https://github.com/Fluidise/clint/commit/c5dc3fb4a51d6d06a63aa337b2e2589ab921f121))
- prepare candidate binary distribution ([#9](https://github.com/Fluidise/clint/pull/9)) ([672a046](https://github.com/Fluidise/clint/commit/672a046818cedd6423fafe0ecab2dee778677f14))
- harden validation and synchronize PR labels ([#10](https://github.com/Fluidise/clint/pull/10)) ([8d7aad2](https://github.com/Fluidise/clint/commit/8d7aad279283904451af87a0f611a3920dcd4499))
- add auto-merge job for validated pull requests ([#11](https://github.com/Fluidise/clint/pull/11)) ([4f60848](https://github.com/Fluidise/clint/commit/4f60848674b49a4c8e6bda943eeb02dfd3a6e979))
- skip CI checks on draft pull requests ([#13](https://github.com/Fluidise/clint/pull/13)) ([c742e55](https://github.com/Fluidise/clint/commit/c742e55f7b2d935fd31ff0fb5efd4166d0f1a178))
- configure renovate bot for dependency and action updates ([#26](https://github.com/Fluidise/clint/pull/26)) ([25e2bfc](https://github.com/Fluidise/clint/commit/25e2bfc1bdfcd55ff0c3281d3667817d653e17e6))


### ❤️ New Contributors

* @Acrazie made their first contribution in [#37](https://github.com/Fluidise/clint/pull/37)



[0.2.0]: https://github.com/Fluidise/clint/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Fluidise/clint/tree/v0.1.0

<!-- generated by git-cliff -->
