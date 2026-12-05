# ADR 0005 : Canaux de distribution et attestations de provenance (`v0.2.0`)

* **Statut :** Accepté le 2026-12-05
* **Date :** 2026-12-05
* **Contexte :** Le cœur de `fluidise-clint` a atteint la parité fonctionnelle (ADR 0004), mais la distribution reste figée sur `v0.1.0` (verrouillée en dur dans `scripts/distribution.py` et `.github/workflows/release.yml`), avec un tap Homebrew pointant encore vers `packages.acrazie.dev` et aucun canal `crates.io`, npm ni GitHub Action officielle.

---

## 1. Contexte

La préparation initiale (`docs/distribution-contract.md`) avait délibérément borné la publication à `0.1.0` en attendant de trancher trois sujets structurels :

1. **Origine binaire et stabilité des URLs :** les archives `0.1.0` incluaient `-{sha12}` dans le nom de fichier, empêchant des URLs prévisibles par version ; le tap Homebrew historique téléchargeait depuis `packages.acrazie.dev`.
2. **Authenticité éditeur sans certificat OS payant :** les binaires ne disposent ni de signature Apple Developer ID / notarisation ni de signature Windows Authenticode. `SHA256SUMS` seul prouve l'intégrité vis-à-vis d'un condensat connu, pas l'identité de l'éditeur.
3. **Canaux d'adoption :** les utilisateurs Rust, macOS, JS/TS et GitHub Actions ne disposent d'aucun point d'installation natif à jour (`schema_version: 2`, `--defaults`, règles ADR 0004).

---

## 2. Décision 1 : Politique de publication post-`0.1.0` et attestations SLSA

* **Politique approuvée à partir de `0.2.0` :** `unsigned-with-slsa-attestation`.
  * Aucune signature éditeur OS (Apple Developer ID / notarisation, Windows Authenticode) et aucune instruction de contournement des contrôles OS (Gatekeeper, SmartScreen).
  * Chaque archive de release (`.tar.gz`, `.zip`) et `SHA256SUMS` sont attestés dans `.github/workflows/release.yml` via **GitHub Artifact Attestations** (`actions/attest-build-provenance`, provenance SLSA générée via OIDC avec `id-token: write` et `attestations: write`).
  * La vérification côté consommateur s'effectue via `gh attestation verify <archive> --repo Fluidise/clint`.
* **Nommage stable des archives :**
  * Builds propres (éligibles à la publication) : `fluidise-clint-<version>-<target>.{tar.gz,zip}` (sans suffixe de commit dans le nom de fichier ni dans le répertoire racine de l'archive). Le commit complet `source_commit` (40 hex) reste consigné dans `PROVENANCE.json` et dans l'attestation SLSA.
  * Builds locaux sur arbre sale (*dirty*) : `fluidise-clint-<version>-<target>-<sha12>-dirty.{tar.gz,zip}`, explicitement marqués `public_distribution_ready: false`.
* **Inventaires de licences et runtime :** la vérification stricte des notices Cargo, `rust-docs` et `licenses/runtime/` (épinglées sur le commit exact de `rustc` 1.99.1) reste obligatoire et bloquante (`fail-closed`). `THIRD-PARTY-NOTICES.md` retire la bannière `PUBLIC DISTRIBUTION BLOCKED` pour les builds propres éligibles tout en conservant l'avertissement conservateur de couverture de licences et la mention d'absence de signature OS.

---

## 3. Décision 2 : GitHub Releases comme origine binaire unique et isolation des tags

* **GitHub Releases (`Fluidise/clint`) devient l'origine binaire unique**, en remplacement de `packages.acrazie.dev`. Tous les canaux consommateurs (Homebrew, wrapper npm, GitHub Action) dérivent leurs téléchargements ou binaires de cette source unique.
* **Isolation des tags de release et des tags flottants d'Action :**
  * `.github/workflows/release.yml` restreint son déclencheur `push.tags` à `'v*.*.*'` (au lieu de `'v*'`).
  * `cliff.toml` restreint `tag_pattern` à `"v[0-9]+\\.[0-9]+\\.[0-9]+"` (au lieu de `"v[0-9].*"`).
  * Ainsi, les tags flottants majeurs utilisés par la GitHub Action (ex. `v0`) ne déclenchent jamais la pipeline de release et ne polluent pas le changelog.

---

## 4. Décision 3 : Canaux retenus pour `v0.2.0` et hors périmètre

### Canaux retenus
1. **GitHub Releases** : 5 cibles natives (`aarch64-apple-darwin`, `x86_64-apple-darwin`, `aarch64-unknown-linux-musl`, `x86_64-unknown-linux-musl`, `x86_64-pc-windows-msvc`) + `SHA256SUMS` + attestations SLSA.
2. **`crates.io` (`fluidise-clint`)** : passage des dépendances runtime de `Cargo.toml` (`lexopt`, `toml`, `serde_json`) en bornes SemVer pour éviter les conflits de résolution chez les consommateurs bibliothèque, tout en conservant `Cargo.lock` et `--locked` pour nos builds binaires. Publication automatisée dans `release.yml` via **crates.io OIDC Trusted Publishing** (`rust-lang/crates-io-auth-action`, `id-token: write`, `cargo publish --locked`, sans secret `CARGO_REGISTRY_TOKEN` persistant). *Prérequis de bootstrap unique* : `crates.io` exige que le crate existe déjà avant de lier un Trusted Publisher ; la création initiale sur `crates.io` est donc réalisée manuellement une fois avec un jeton API éphémère (en publiant `0.2.0` ou en bootstrappant `0.1.0`), immédiatement révoqué après liaison OIDC. Un pré-contrôle idempotent (`crates.io/api/v1/crates/fluidise-clint/<version>`) saute proprement l'étape si la version exacte est déjà publiée (HTTP 200), évitant toute collision lors du bootstrap `0.2.0` ou d'une relance.
3. **Homebrew (`Fluidise/homebrew-tap`)** : migration de `Formula/fluidise-clint.rb` vers GitHub Releases et `--stdin --defaults`, générée de façon déterministe par `scripts/distribution.py homebrew-formula` et proposée automatiquement par PR depuis `release.yml` via le secret `HOMEBREW_TAP_TOKEN` scopé uniquement sur `Fluidise/homebrew-tap` (échec explicite si absent).
4. **npm (`@fluidise/clint`)** *(PR 2)* : paquet wrapper + 5 sous-paquets binaires en `optionalDependencies`, zéro script `postinstall`, publié via npm OIDC Trusted Publishing.
5. **GitHub Action co-localisée (`action.yml`)** *(PR 3)* : Action `node24` sans dépendance externe à la racine de `Fluidise/clint`, en lecture seule compatible forks (`contents: read`), vérifiant l'attestation SLSA et `SHA256SUMS` avant exécution.

### Hors périmètre / différés
* **Différés :** PyPI, hook `pre-commit`.
* **Exclus :** dépôt séparé `Fluidise/clint-action`, signature OS (Apple Developer ID / Authenticode), commentaires automatiques de PR sur forks, Linuxbrew, APT/APK, Winget/Scoop, Windows ARM64, et toute modification du contrat cœur du CLI (ADR 0001, ADR 0002, ADR 0004).

---

## 5. Conséquences

* La chaîne de release est strictement ordonnée : `source` → `candidate` (5 runners natifs) → `publish` (`verify-release`, `SHA256SUMS`, attestations SLSA, `gh release create`) → jobs aval en parallèle (`publish-crates-io`, `publish-homebrew-pr`, et ultérieurement `publish-npm`).
* Les invariants de packaging (`tests/test_distribution.py`) et la vérification d'empaquetage crate (`cargo package --locked --list`, `cargo publish --dry-run --locked`) sont exécutés en continu dans `.github/workflows/ci.yml`.
* Toute régression post-publication se corrige par un patch (`v0.2.1`), les publications `crates.io`, `npm` et tags GitHub Releases étant immutables.
