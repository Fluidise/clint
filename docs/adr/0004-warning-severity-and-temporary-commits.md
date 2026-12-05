# ADR 0004 : Niveau d'avertissement, commits temporaires et nouveaux écarts concurrentiels

* **Statut :** Accepté le 2026-12-05 (« ok »)
* **Date :** 2026-12-05
* **Contexte :** Revue des fonctionnalités de `gitlint`, `committed` (crate-ci), `git-sumi` et `conform` (siderolabs), en complément de l'[ADR 0001](0001-competitor-feature-gaps-and-evolution-tracks.md) (`commitlint`, `cocogitto`, `convco`, `commitizen`). Sources : documentation publique, sans exécution locale de ces quatre outils.

---

## 1. Contexte

Aujourd'hui, toute violation détectée par `fluidise-clint` est bloquante : `status` vaut `valid` si et seulement si `diagnostics` est vide, sinon `invalid` (exit 1). Les concurrents distinguent au contraire plusieurs niveaux de sévérité (`commitlint` : 0/1/2 ; `gitlint` et `committed` : activation/désactivation par règle). Ce modèle binaire pose deux problèmes :

1. Une nouvelle règle de style (longueur des lignes du corps, mots interdits…) ne peut pas être introduite progressivement : elle bloque dès son activation.
2. Les commits `fixup!`/`squash!` sont toujours rejetés (`commit.temporary.not_allowed`). C'est correct en CI sur la branche cible, mais cela bloque dans un hook `commit-msg` local le workflow légitime `git commit --fixup` + `git rebase --autosquash`. `commitlint` les ignore par défaut ; `committed` rend ce contrôle désactivable (`no_fixup`).

Les nouveaux écarts relevés (section 4) rendent la question de la sévérité préalable : elle doit être tranchée avant d'empiler de nouvelles règles.

---

## 2. Décision 1 : introduire un niveau d'avertissement

### 2.1 Modèle

* Chaque diagnostic de source `message` porte un champ **`severity`** : `"error"` ou `"warning"`. Les diagnostics de source `configuration`, `arguments` et `tool` sont toujours `"error"`.
* Le `code` identifie la règle ; la sévérité dépend de la politique. Un même code peut donc apparaître en `error` ou en `warning` selon la configuration.
* **Statut et code de sortie :**

  | Diagnostics présents | `status` | Exit |
  | :--- | :--- | :---: |
  | aucun | `valid` | 0 |
  | uniquement des `warning` | `valid` | 0 |
  | au moins une `error` | `invalid` | 1 |

  Aucun nouveau statut n'est créé : les consommateurs qui ne lisent que `status` et le code de sortie gardent le même comportement.
* **Plafond de 20 diagnostics :** le plafond reste global. Le `status` est déterminé par **toutes** les violations détectées, pas seulement par celles conservées : un avertissement ne peut jamais masquer une erreur. Les erreurs sont conservées en priorité sur les avertissements.
* **Sortie `--human` :** les lignes de diagnostic sur `stderr` sont préfixées par `error` ou `warning`.

### 2.2 Configuration

Une table `[commit.severity]` associe un code de règle à `"error"`, `"warning"` ou `"off"` :

```toml
[commit]
version = 1
max-title-length = 72

[commit.severity]
"commit.title.too_long" = "warning"
"commit.temporary.not_allowed" = "off"
```

* Seules les **règles de politique** sont réglables (13 codes) : `commit.type.not_allowed`, `commit.scope.not_allowed`, `commit.title.too_long`, `commit.temporary.not_allowed`, les 5 règles de style (`commit.description.case`, `commit.description.trailing_period`, `commit.title.too_short`, `commit.body.line_too_long`, `commit.body.too_short`, par défaut `"warning"`) et les 4 règles de gouvernance (`commit.footer.signed_off_by_missing`, `commit.ticket.missing`, `commit.title.forbidden_word`, `commit.scope.missing`, par défaut `"error"`).
* Les **violations de la spécification Conventional Commits** (`commit.header.invalid`, `commit.type.case`, `commit.body.invalid`, `commit.footer.invalid`) restent toujours des erreurs : les affaiblir rendrait le message non analysable par les outils en aval (changelog, bump). Les cibler dans `[commit.severity]` est une erreur de configuration (exit 2).
* Un code inconnu ou une valeur hors de l'énumération est une erreur de configuration.
* `"off"` désactive la règle. Un réglage `"off"` pour une règle sans paramètre actif (ex. `title.too_long` sans `max-title-length`) n'a pas d'effet et n'est pas une erreur.
* Pas de surcharge de règles de politique en ligne de commande : conformément à l'[ADR 0002](0002-explicit-policy-selection.md), la politique vient exclusivement de `--config` ou `--defaults`. Un appelant qui veut une politique différente (hook local vs CI) passe un autre fichier. L'option `--strip-comments` fait exception par nature : il s'agit d'un drapeau de prétraitement d'entrée (compatible avec `--defaults` et `--config`, combiné par OU logique avec `[commit] strip-comments`), distinct de toute surcharge de règle ou de sévérité.

### 2.3 Compatibilité

L'invariant « `valid` ⇒ `diagnostics` vide » disparaît : un consommateur qui traite tout diagnostic comme un échec se tromperait. Le changement est donc **cassant pour le schéma JSON** : `schema_version` passe à `2`. Avec `--defaults` ou sans table `[commit.severity]`, aucune règle n'est en `warning` et les verdicts restent identiques à la v1 ; seuls `schema_version` et le champ `severity` changent. L'API Rust expose `Severity` sur `Diagnostic`.

---

## 3. Décision 2 : `fixup!` / `squash!` deviennent configurables

* Le contrôle passe par la table `[commit.severity]` avec la clé `"commit.temporary.not_allowed"`, sans clé dédiée :

  | Valeur | Effet |
  | :--- | :--- |
  | `"error"` *(défaut)* | Comportement actuel : rejet, exit 1. |
  | `"warning"` | `status: valid`, exit 0, avertissement `commit.temporary.not_allowed`. |
  | `"off"` | `status: ignored`, `reason: "temporary"`, exit 0 — même traitement que les merges et reverts exemptés. |

* **Le défaut reste `"error"`.** Ainsi `--defaults` reste la politique stricte adaptée à la CI et à la branche cible, et aucun appel existant ne change de verdict. Un commit temporaire n'a pas vocation à atteindre `main`.
* **Usage recommandé :** un fichier de politique local pour le hook `commit-msg` (`"warning"` ou `"off"`) et la politique stricte en CI. La sélection explicite de l'ADR 0002 rend cette séparation simple et visible.
* En `"warning"` comme en `"off"`, le reste du titre (`fixup! <titre d'origine>`) n'est pas revalidé : le commit sera fusionné puis réécrit, et le titre d'origine a déjà été contrôlé.
* Le préfixe `amend!` (Git ≥ 2.32, `git commit --fixup=amend:`) est traité comme `fixup!` et `squash!`.

---

## 4. Nouveaux écarts et décisions de périmètre

### 4.1 Pistes acceptées (règles purement textuelles, réglables via `[commit.severity]`)

| Règle implémentée | Clé `[commit]` | Code | Présente dans | Sévérité par défaut une fois activée |
| :--- | :--- | :--- | :--- | :---: |
| Casse de la description (`"lowercase"` \| `"any"`) | `subject-case` | `commit.description.case` | `commitlint`, `gitlint` | `warning` |
| Interdiction du point final dans la description | `forbid-trailing-period` | `commit.description.trailing_period` | `commitlint`, `gitlint`, `committed` | `warning` |
| Longueur min du titre (code points Unicode) | `min-title-length` | `commit.title.too_short` | `commitlint`, `gitlint` | `warning` |
| Longueur max des lignes du corps et des footers (lignes `http://`/`https://` exemptées) | `max-body-line-length` | `commit.body.line_too_long` | `commitlint`, `gitlint`, `committed` | `warning` |
| Corps obligatoire / longueur min du corps (hors footers ; `1` = non vide) | `min-body-length` | `commit.body.too_short` | `gitlint`, `conform`, `commitlint` | `warning` |
| Trailer `Signed-off-by` obligatoire (DCO) | `require-signed-off-by` | `commit.footer.signed_off_by_missing` | `commitlint`, `conform` | `error` |
| Référence de ticket obligatoire (`<PREFIX><1+ chiffres ASCII>`) | `require-ticket-prefixes` | `commit.ticket.missing` | `conform`, `commitlint` | `error` |
| Mots interdits dans le titre (mot entier ASCII insensible à la casse) | `forbidden-title-words` | `commit.title.forbidden_word` | `gitlint`, `committed` | `error` |
| Scope obligatoire | `require-scope` | `commit.scope.missing` | `commitlint` | `error` |
| Patterns d'ignore par **préfixe littéral** de titre (sensible à la casse) | `ignore-prefixes` | — | `commitlint`, `gitlint` | — (`status: ignored`, `reason: "prefix"`) |

Chaque règle est désactivée tant que sa clé n'est pas configurée, émet un code stable et un `span` précis, et respecte les bornes existantes (1 MiB en entrée, 256 KiB en sortie, 20 diagnostics). Les listes de motifs (`ignore-prefixes`, `require-ticket-prefixes`, `forbidden-title-words`) sont bornées à **64 entrées uniques non vides d'au plus 128 octets chacune**, sans caractère de contrôle (`\n`, `\r`, etc.). Après le `strip-comments` optionnel, les exemptions sont évaluées dans l'ordre exact : `ignore-merges` / `ignore-reverts` → `ignore-prefixes` → commits temporaires (`fixup!`, `squash!`, `amend!`).

### 4.2 Non-goals ajoutés

| Fonctionnalité | Présente dans | Raison |
| :--- | :--- | :--- |
| Règles par expression régulière libre | `gitlint`, `git-sumi` | Dépendance supplémentaire et risque de backtracking pathologique sur une entrée de 1 MiB ; les préfixes littéraux couvrent les cas identifiés. |
| Détection du mode impératif, correcteur orthographique | `committed`, `conform` | Heuristiques linguistiques non déterministes, avec des faux positifs. |
| Signature GPG, identité, interdiction des merges dans une PR, un seul commit par PR, mention des fichiers modifiés | `conform`, `committed`, `gitlint` | Exigent l'accès au dépôt Git, ce qu'exclut l'ADR 0002. |
| Plugins / règles utilisateur en Python ou JS | `gitlint`, `commitlint` | Exécution de code dynamique, contraire à l'exécution hermétique. |
| Gitmoji | `git-sumi` | Hors spécification Conventional Commits ; à réévaluer sur demande concrète. |

### 4.3 Hors cœur, à traiter séparément

Distribution : GitHub Action (commits et titre de PR), hook pour `pre-commit`, paquets PyPI/npm. Ces intégrations appellent le binaire sans en modifier le contrat et relèvent du [contrat de distribution](../distribution-contract.md).

---

## 5. Conséquences

1. **Ordre de mise en œuvre :**
   1. Schéma v2 et champ `severity`, table `[commit.severity]` (décisions 1 et 2), avec `amend!`.
   2. Patterns d'ignore par préfixe.
   3. Règles de la section 4.1, une par changement.
2. **Rupture :** `schema_version: 2`. Les intégrations qui vérifient `schema_version == 1` ou supposent `valid` ⇒ `diagnostics` vide doivent migrer ; à annoncer dans le CHANGELOG.
3. **Invariants inchangés :** aucune écriture, aucun réseau, aucun sous-processus, aucune découverte Git, entrée bornée à 1 MiB, JSON strict par défaut.
4. **Tests attendus :** avertissements seuls ⇒ `valid`/0 ; erreur et avertissements ⇒ `invalid`/1 ; plafond saturé d'avertissements avec une erreur détectée ⇒ `invalid` ; rejet de `[commit.severity]` sur une règle de spécification ou un code inconnu ; trois valeurs pour `fixup!`, `squash!` et `amend!` ; sortie `--defaults` identique à la v1 hormis `schema_version` et `severity`.
