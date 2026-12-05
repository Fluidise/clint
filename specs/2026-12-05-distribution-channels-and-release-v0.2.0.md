# Spec : Distribution & adoption (`v0.2.0`)

Date : 2026-12-05
Dépôt : `Fluidise/clint`

## 1. Starting point

### Why
Le cœur de `fluidise-clint` a atteint la parité fonctionnelle avec ses concurrents (ADR 0004 : sévérités `warning`/`off`, `strip-comments`, `ignore-prefixes`, 9 règles de politique textuelle), mais son adoption hors écosystème Rust reste bloquée :
- La seule release publiée (`v0.1.0`, 2026-10-25) précède `schema_version: 2` et toutes les règles ADR 0004.
- `scripts/distribution.py` bloque toute release dont la version diffère de `0.1.0`.
- `Fluidise/homebrew-tap` pointe encore vers `packages.acrazie.dev` avec un bloc `test do` cassé depuis l'ADR 0002 (sans `--defaults`).
- Aucune GitHub Action officielle, aucun paquet npm (`npm`/`pnpm`/`yarn`/`bun`/`deno`) et aucune publication `crates.io` n'existent.

### Current state (vérifié le 2026-12-05)
- **GitHub Releases (`v0.1.0`)** : `.github/workflows/release.yml` a publié `v0.1.0` le `2026-10-25T13:31:30Z` (5 cibles natives + `SHA256SUMS` ; `gh release view v0.1.0`). Les noms d'archives incluent `-{source[:12]}` (`scripts/distribution.py:253`), ce qui empêche des URLs stables par version.
- **Verrous `0.1.0`** : `scripts/distribution.py:129-142,261-266,300` et `.github/workflows/release.yml:156` codent `0.1.0` en dur (`publisher_signing_policy`, `public_distribution_ready`, `THIRD-PARTY-NOTICES.md`, note de release).
- **Conflit de tags Action / Release** : `.github/workflows/release.yml:4-6,45-50` se déclenche sur `v*` et exige `vX.Y.Z == Cargo.toml` ; `cliff.toml:93` utilise `tag_pattern = "v[0-9].*"`.
- **Homebrew tap** : `Fluidise/homebrew-tap` (public, `Formula/fluidise-clint.rb`, `gh api` 2026-12-05) télécharge depuis `https://packages.acrazie.dev/lint/0.1.0/...` et appelle `fluidise-clint --stdin` sans `--defaults`. `.github/workflows/distribution.yml:71` épingle le commit `a59bbe0129e05f8e211647427fb19fbe5357c322` et `scripts/distribution.py:320-328` valide exactement 2 remplacements de `--stdin"`.
- **Registres externes et secrets** : `crates.io` (`fluidise-clint`), `npm` (`@fluidise/clint`, `fluidise-clint`) retournent `404` (`curl` 2026-12-05). `Fluidise/clint` a `0` secret (`gh secret list`) et `0` variable (`gh api .../actions/variables`).
- **Crate Rust et toolchain** : `Cargo.toml:3` est à `0.1.0` ; `Cargo.toml:14-16` épingle `lexopt`, `toml`, `serde_json` avec `=` exact (bloquant pour les consommateurs bibliothèque de `src/lib.rs`). `rust-toolchain.toml:2` et `licenses/runtime/{common,musl-1.2.5}/SOURCES.json` épinglent Rust `1.99.1` (`commit-hash: 58cf8f9c35b355199727627d07ae34a4e2846d67`).
- **Tests et CI** : `tests/test_distribution.py` passe localement (20/20 tests, `0.167s`), mais n'est pas exécuté dans `.github/workflows/ci.yml`. `.github/workflows/ci.yml:152-166` auto-merge toute PR non-draft dès que `test` et `coverage` sont verts.
- **Docs obsolètes** : `USAGE.md:3` mentionne encore `JSON schema 1` (contradiction avec `USAGE.md:46` `schema_version: 2`) ; `docs/distribution.md:49` mentionne Python 3.12 alors que `release.yml` / `distribution.yml` utilisent Python `3.15`.

### First task, before any code
1. Re-vérifier `git fetch origin` et l'état de `origin/main` (vérifier que `Cargo.toml`, `scripts/distribution.py`, `release.yml` et `Fluidise/homebrew-tap` n'ont pas divergé).
2. Avant la première exécution de la release `v0.2.0` (prérequis humains externes) :
   - Créer/vérifier l'organisation npm `@fluidise` et configurer **npm OIDC Trusted Publishing** pour `@fluidise/clint` et les 5 sous-paquets plateformes sur `Fluidise/clint` (`.github/workflows/release.yml`).
   - Configurer **crates.io OIDC Trusted Publishing** pour `fluidise-clint` sur `Fluidise/clint` (`.github/workflows/release.yml`). *Bootstrap initial requis* : `fluidise-clint` n'existant pas encore sur `crates.io` (`404`), la toute première publication doit être effectuée manuellement une unique fois avec un jeton API éphémère (`cargo publish --locked`, soit sur `0.2.0` soit en bootstrap sur `0.1.0`), puis la liaison Trusted Publishing OIDC est configurée sur `crates.io` et le jeton révoqué immédiatement (le workflow reste strictement OIDC sans secret `CARGO_REGISTRY_TOKEN` et ignore idempotemment la publication si la version exacte existe déjà en HTTP 200 sur `crates.io`).
   - Créer le secret `HOMEBREW_TAP_TOKEN` (fine-grained PAT ou GitHub App limité en écriture au seul dépôt `Fluidise/homebrew-tap`, permissions `contents: write` et `pull-requests: write`) dans `Fluidise/clint`.

---

## 2. Goals and non-goals

### Goals
1. **Releases binaires `v0.2.0` sur GitHub Releases (origine binaire unique)** : débloquer les releases post-`0.1.0` dans `scripts/distribution.py` et `.github/workflows/release.yml` avec la politique **non signé OS + GitHub Artifact Attestations (SLSA provenance via OIDC) + `SHA256SUMS`**, et des noms d'archives stables sans SHA pour les builds propres (`fluidise-clint-<version>-<target>.{tar.gz,zip}` ; `-{sha12}-dirty` pour les builds locaux dirty).
2. **GitHub Action officielle co-localisée (`action.yml` à la racine de `Fluidise/clint`)** : Action JavaScript `using: 'node24'` sans dépendance externe (un unique fichier `.mjs`, zéro `node_modules`) qui télécharge le binaire depuis GitHub Releases, vérifie son attestation SLSA et son `SHA256SUMS`, et valide le titre de PR et/ou les commits (`git log -z`) en lecture seule compatible forks (`contents: read`), avec logs, annotations GitHub et Job Summary.
3. **Homebrew (`Fluidise/homebrew-tap`)** : migrer `Formula/fluidise-clint.rb` de `packages.acrazie.dev` vers GitHub Releases et `--stdin --defaults`, adapter `distribution.yml` et `scripts/distribution.py homebrew` en cohérence, et ouvrir automatiquement une PR de mise à jour sur `Fluidise/homebrew-tap` depuis `release.yml` via `HOMEBREW_TAP_TOKEN`.
4. **Écosystème JS/TS (`@fluidise/clint` sur npm)** : publier `@fluidise/clint` + 5 sous-paquets binaires en `optionalDependencies` (`@fluidise/clint-{darwin-arm64,darwin-x64,linux-arm64,linux-x64,win32-x64}`), sans script `postinstall` (compatible `npm`, `pnpm` v10, `yarn`, `bun` et `deno`), publié via **npm OIDC Trusted Publishing** (`id-token: write`, provenance npm automatique).
5. **`crates.io` (`fluidise-clint`)** : convertir les dépendances exactes `=` de `Cargo.toml` en bornes SemVer (tout en gardant `Cargo.lock` et `--locked` pour nos builds binaires) et publier `fluidise-clint` via **crates.io OIDC Trusted Publishing** (`id-token: write`).

### Non-goals
- **PyPI** *(deferred)* : non retenu dans cette vague.
- **Hook `pre-commit`** *(deferred)* : non retenu dans cette vague.
- **Dépôt séparé `Fluidise/clint-action`** : complexité de maintenance inutile à ce stade ; `action.yml` reste co-localisé dans `Fluidise/clint`.
- **Signature éditeur OS (Apple Developer ID / notarisation / Windows Authenticode)** : hors périmètre `v0.2.0` ; l'authenticité éditeur passe par GitHub Artifact Attestations (SLSA).
- **Commentaires automatiques de PR depuis la GitHub Action** : incompatible avec les PR de forks sous `pull_request` sans exposer `pull_request_target`.
- **Modification du contrat cœur du CLI** (ajout de `--rev-range`, découverte Git, réseau ou écriture disque) : exclu par ADR 0001, ADR 0002 et ADR 0004 §4.2.
- **Canaux additionnels** : Linuxbrew, APT, APK, Winget, Scoop, Windows ARM64.
- **Changement de toolchain Rust dans `rust-toolchain.toml`** : reste épinglé à `1.99.1` pour préserver la validité des inventaires `licenses/runtime/*/SOURCES.json`.

---

## 3. Constraints

### Invariants

| Invariant | Où il est garanti / détecté | Vérification |
| :--- | :--- | :---: |
| Cœur CLI inchangé : zéro réseau, zéro sous-processus, zéro écriture, politique explicite `--defaults`/`--config`, bornes 1 MiB / 256 KiB / 20 diagnostics (ADR 0001, 0002, 0004) | `src/`, `tests/cli.rs`, `tests/engine.rs`, `tests/properties.rs` | Machine |
| Intégrité & conformité des archives : builds `--locked`, inventaires licences Cargo/Rust/musl vérifiés, extraction sûre, aucun écrasement silencieux (`docs/distribution-contract.md`) | `scripts/distribution.py`, `tests/test_distribution.py` (exécuté dans `ci.yml`), `verify-release` | Machine |
| Aucune injection shell dans `action.yml` : titres de PR et messages de commit jamais interpolés dans un shell, transmis uniquement via `env:` / `stdin` / `execFileSync` | `action.yml`, script `node24` `.mjs`, workflow E2E avec métacaractères shell | Machine |
| Aucun script `postinstall` dans `@fluidise/clint` ni ses 5 sous-paquets binaires | Manifests `package.json` générés + tests `npm`/`pnpm --ignore-scripts` | Machine |
| Aucun auto-merge silencieux d'une PR touchant la pipeline de release | Toutes les PRs ouvertes en `--draft` (garde contre `.github/workflows/ci.yml:152-166`) | Humain |
| Version unique `Cargo.toml` synchronisée sur tous les canaux | `scripts/distribution.py` + `release.yml` (`source` + `verify-release`) | Machine |

### Compatibility

| Surface | Avant | Après (`v0.2.0`) |
| :--- | :--- | :--- |
| Noms d'archives GitHub Releases propres | `fluidise-clint-<ver>-<target>-<sha12>.{tar.gz,zip}` | `fluidise-clint-<ver>-<target>.{tar.gz,zip}` (le SHA complet reste dans `PROVENANCE.json` et l'attestation SLSA ; builds locaux dirty conservent `-{sha12}-dirty`) |
| Origine Homebrew (`Fluidise/homebrew-tap`) | `https://packages.acrazie.dev/lint/0.1.0/...` et `--stdin` | GitHub Releases `Fluidise/clint` et `--stdin --defaults` |
| Trigger `release.yml` & `cliff.toml` | `tags: ['v*']` / `tag_pattern = "v[0-9].*"` | `tags: ['v*.*.*']` / `tag_pattern = "v[0-9]+\\.[0-9]+\\.[0-9]+"` (les tags flottants d'Action `v0` ne déclenchent pas de release) |
| `Cargo.toml` dépendances | Pins exacts `=` (`"=0.3.2"`, `"=1.2.3"`, `"=1.0.154"`) | Bornes SemVer (`"0.3.2"`, `"1.2.3"`, `"1.0.154"`) ; `Cargo.lock` + `--locked` inchangés |
| Docs (`USAGE.md:3`, `docs/distribution.md:49`) | `JSON schema 1` / Python 3.12 | Alignés sur `schema_version: 2` et Python `3.15` |

### Permissions

| Acteur / Job | Permissions GitHub | Secrets / Auth | Entrée non fiable ? |
| :--- | :--- | :--- | :---: |
| `ci.yml`, `distribution.yml` | `contents: read` | Aucun | Oui (PR forks sur `ci.yml`) |
| `release.yml` (`source`, `candidate`) | `contents: read` | Aucun | Non (tag mainteneur) |
| `release.yml` (`publish-github-release`) | `contents: write`, `id-token: write`, `attestations: write` | `GITHUB_TOKEN` + OIDC | Non |
| `release.yml` (`publish-homebrew-pr`) | `contents: read` | `HOMEBREW_TAP_TOKEN` (scopé `Fluidise/homebrew-tap` uniquement) | Non |
| `release.yml` (`publish-npm`) | `contents: read`, `id-token: write` | OIDC Trusted Publishing npm | Non |
| `release.yml` (`publish-crates-io`) | `contents: read`, `id-token: write` | OIDC Trusted Publishing crates.io | Non |
| `action.yml` (dépôts consommateurs) | `contents: read` | Aucun | **Oui** (titres PR, messages de commits) |

### Entrypoints
- **`release.yml` (`push: tags: ['v*.*.*']` / `workflow_dispatch`)** :
  - Refuse tout tag ne correspondant pas à `^v[0-9]+\.[0-9]+\.[0-9]+$` ou différent de `Cargo.toml`.
  - Refuse de publier si un des 5 runners natifs échoue ou si `verify-release` détecte un arbre dirty, une cible manquante/dupliquée ou une non-conformité de provenance/licences.
  - Propriétaires uniques d'effets irréversibles : `publish-github-release` (GitHub Release + `SHA256SUMS` + attestations SLSA ; échoue si la release existe déjà), puis en parallèle après succès : `publish-homebrew-pr` (PR vers `Fluidise/homebrew-tap` ; échoue explicitement si `HOMEBREW_TAP_TOKEN` est absent), `publish-npm` (5 sous-paquets plateformes puis `@fluidise/clint`), `publish-crates-io` (`cargo publish --locked`).
- **`action.yml` (co-localisé, `using: 'node24'`)** :
  - Entrées par défaut : `check-pr-title: true`, `check-commits: false`, `version` épinglé par défaut à la version de l'Action (surchargeable), `config` vide par défaut (`--defaults`).
  - Refuse d'exécuter un binaire dont l'attestation SLSA ou le `SHA256SUMS` échoue.
  - Refuse explicitement (message clair demandant `fetch-depth: 0`) si `check-commits: true` et que le commit de base est absent du clone superficiel.
  - Passe `--config <path>` ou `--defaults` (jamais les deux), relaie les diagnostics en logs, annotations GitHub (`::error::` / `::warning::`) et Job Summary.
  - Exemple limite : un titre PR contenant `feat: $(id) \`uname\` "x"` est transmis via `env:`/`stdin` à `fluidise-clint` sans interprétation shell.
- **`@fluidise/clint` (CLI wrapper npm/pnpm/yarn/bun/deno)** :
  - Résout le sous-paquet binaire de la plateforme courante et exécute le binaire en relayant `stdin`, `stdout`, `stderr` et le code de sortie exact (`0`/`1`/`2`).
  - Refuse explicitement avec message d'erreur non nul sur plateforme non supportée (ex. FreeBSD, Windows ARM64) ou si le sous-paquet optionnel est absent.

### Ordering and cutover
Livraison en **3 PRs séquentielles**, toutes ouvertes en **`--draft`** :
1. **PR 1 — Pipeline `v0.2.0`, Homebrew & `crates.io`** : déblocage `scripts/distribution.py`, noms d'archives sans SHA, attestations SLSA dans `release.yml`, restriction triggers `release.yml`/`cliff.toml`, `Cargo.toml` SemVer + job `publish-crates-io` OIDC, job `publish-homebrew-pr` + adaptation `scripts/distribution.py homebrew`, ajout `tests/test_distribution.py` et `cargo publish --dry-run --locked` à `ci.yml`, ADR 0005 et nettoyage docs.
2. **PR 2 — Packaging npm (`@fluidise/clint`)** : générateur des 6 paquets (`@fluidise/clint` + 5 `optionalDependencies`, zéro `postinstall`), wrapper JS, job `publish-npm` OIDC dans `release.yml`, tests multi-runtimes.
3. **PR 3 — GitHub Action (`action.yml`) & documentation d'installation** : `action.yml` (`node24` zéro-dep), workflow E2E dédié sur GitHub Actions, mise à jour `README.md` / `USAGE.md`.
- **Cutover `v0.2.0`** : une fois les 3 PRs mergées et les 3 prérequis humains configurés, tag `v0.2.0` → exécution `release.yml` → fusion de la PR générée sur `Fluidise/homebrew-tap` → mise à jour du commit épinglé dans `distribution.yml:71`.
- **Rollback** : les publications `crates.io`, `npm` et tags GitHub Releases étant immutables, toute régression post-release est corrigée par un patch `v0.2.1` (yank `crates.io` / `npm deprecate` si nécessaire).

### Promote on merge
- Créer `docs/adr/0005-distribution-channels-and-release-attestations.md` (politique post-`0.1.0` non signée + SLSA attestations, GitHub Releases comme origine binaire unique remplaçant `packages.acrazie.dev`, canaux retenus).
- Mettre à jour `docs/distribution.md` et `docs/distribution-contract.md` pour refléter le nommage sans SHA, les attestations SLSA et le passage à `v0.2.0`.

### Stop and ask / left to the agent
- **Stop and ask** : si npm OIDC Trusted Publishing exige une création initiale manuelle des 6 paquets avant liaison OIDC, si `rust-toolchain.toml` doit être monté au-delà de `1.99.1`, ou si un runner GitHub Actions de la matrice 5 cibles n'est plus disponible.
- **Left to the agent** : organisation interne des scripts dans `scripts/`, découpage interne des suites de tests Python/JS, mise en forme Markdown du Job Summary de l'Action.

---

## 4. Proof

### Verifies on
- **CI `Fluidise/clint`** (`ubuntu-latest`, `macos-latest`, `windows-latest`) + **matrice native `distribution.yml`** (`macos-15`, `macos-15-intel`, `ubuntu-24.04-arm`, `ubuntu-24.04`, `windows-2022`).
- **Environnement local** : `cargo`, `python3`, `brew`, `npm`, `node`, `uv`, `gh`.
- **Prérequis humains avant release `v0.2.0`** : org npm `@fluidise` + OIDC Trusted Publishers, Trusted Publisher `crates.io`, secret `HOMEBREW_TAP_TOKEN`.

| # | Proves | Surface | Check | Where it runs | Pass signal |
| :--- | :--- | :--- | :--- | :--- | :--- |
| 1 | Invariants packaging, noms sans SHA, attestations, Homebrew & refus `verify-release` | `scripts/distribution.py`, `release.yml`, `distribution.yml` | `PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s tests -p 'test_distribution.py' -v` | Local + `ci.yml` | Tous les tests passent, exit 0 |
| 2 | Construction & exécution réelle des 5 cibles + répétition Homebrew | Archives `.tar.gz`/`.zip` sur 5 OS/arch | Exécution distante de `.github/workflows/distribution.yml` | GitHub Actions (5 runners natifs) | 5/5 jobs verts, binaires extraits + smoke tests JSON `schema_version: 2` passés |
| 3 | Empaquetage `crates.io` valide avec bornes SemVer | `Cargo.toml` + `Cargo.lock` | `cargo package --locked --list` et `cargo publish --dry-run --locked` | Local + `ci.yml` | Exit 0 sans avertissement bloquant |
| 4 | Wrapper `@fluidise/clint` sans `postinstall`, codes de sortie et JSON exacts | Paquets npm assemblés localement | Exécution réelle via `npm`, `pnpm` (`--ignore-scripts`), `yarn`, `bun`, `deno` (runtimes disponibles) sur message valide (exit 0), invalide (exit 1) et erreur CLI (exit 2) | Local / CI | Chaque runtime testé retourne le statut JSON et le code de sortie exacts, zéro script lifecycle exécuté |
| 5 | GitHub Action E2E (PR title, commits, forks, métacaractères, shallow clone, config/defaults, vérification binaire) | `action.yml` sur GitHub Actions | Workflow de test réel exécutant `./` sur Linux et Windows (valide, invalide, `$(id)` dans titre, `check-commits: true` OK + refus sur `fetch-depth: 1`, `--config` vs `--defaults`) | GitHub Actions (`ubuntu-latest`, `windows-latest`) | Tous les cas attendus passent / échouent exactement comme spécifié |
| 6 | Non-régression cœur CLI | `fluidise-clint` | `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked --all-targets`, `cargo test --locked --doc` | Local + `ci.yml` | 100 % vert, exit 0 |

### After deploy (`v0.2.0`, une fois le tag publié et la PR Homebrew mergée)
1. `gh attestation verify <archive-v0.2.0> --repo Fluidise/clint` → exit 0 (provenance SLSA vérifiée).
2. `brew install Fluidise/tap/fluidise-clint && brew test Fluidise/tap/fluidise-clint` → exit 0.
3. `npx @fluidise/clint@0.2.0 --version` (et `pnpm dlx` / `bunx` / `deno run -A npm:@fluidise/clint@0.2.0`) → `fluidise-clint 0.2.0`.
4. `cargo install --locked fluidise-clint@0.2.0 && fluidise-clint --version` → `fluidise-clint 0.2.0`.
