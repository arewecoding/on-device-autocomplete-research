---
title: "fix: Resolve code review findings via multi-subagent orchestration"
type: fix
date: 2026-11-04
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-plan-bootstrap
execution: code
---

## Goal Capsule

- **Objective:** The KaTeX autocomplete workspace is free of confirmed code review defects across completion candidate generation, SQLite persistence, and dataset validation, certified clean by comprehensive test suites and a passing Compound Engineering review gate.
- **Means:** Concurrent execution of three file-isolated subagents for targeted fixes and unit tests, followed by orchestrator workspace build/test verification and an iterative `ce-code-review` audit loop (KTD1, KTD2).
- **Authority Hierarchy:**
  1. Correctness and mathematical validity of KaTeX completions and database isolation.
  2. Workspace test suites, TypeScript compilation flags, and lint/formatting invariants.
  3. Execution efficiency through file-isolated concurrent subagents.
- **Stop Conditions:**
  - Full workspace verification passes: `npm run typecheck`, `npm test` (all 19 Vitest suites), `npm run format:check`, `npm run lint`, `npm run build`, and `npm run eval:check`.
  - Compound Engineering code review (`/ce-code-review`) finishes with zero remaining P0/P1 actionable findings.
- **Execution Profile:** Multi-agent concurrent dispatch with central orchestrator integration and review looping.
- **Handoff:** The orchestrator agent executes the plan using subagent invocations, verifies all gates, and reports results to the user.

---

## Product Contract

### Summary
Resolves the 11 defects identified and confirmed during the Phase 2D code review across candidate replacement range calculation, hypothetical validation of nested environments, SQLite memory FTS5 synchronization and concurrency isolation, dataset validation PII regex boundaries, and structural-duplicate reporting gating. Work is executed through 3 specialized, concurrent subagents partitioned along non-overlapping file boundaries, followed by workspace verification and a `/ce-code-review` quality certification gate.

### Problem Frame
During the code review of the KaTeX autocomplete engine and dataset ingestion pipeline, 11 issues (8 P1 and 3 P2) were confirmed:
1. Completion candidates on non-empty selections emit ranges that omit the leading backslash, producing double-backslash edits (e.g. `\\sqrt{}`) when applied by external clients, masked only by a validation-time hack in `applyTextEdit`.
2. Hypothetical closure construction closes groups before environments, generating invalid syntax for nested structures (e.g. `{ \begin{matrix} ... } \end{matrix}`).
3. Memory candidate generation returns records that have zero prefix evidence, breaking engine abstention on unknown commands.
4. SQLite formula upserts only write to `formula_records` and skip `formula_features` and `formula_fts`, leaving the search index stale.
5. In-memory retriever caching in `SqliteFormulaRetriever` causes race conditions across concurrent searches and resurrects out-of-scope records on empty matches.
6. Dataset validation PII filters fail on snake_case words (`_salary`) due to regex `\b` word-boundary rules, while valid structural variants carry duplicate IDs despite being within quota.
7. Unit test suites have coverage gaps for unclosed environments, multi-token FTS searches, and split leakage isolation.

Resolving these issues in a single monolithic edit risks regression and cognitive overload. Partitioning the work into isolated subagents ensures clean separation of concerns and parallel execution without file contention.

### Requirements

- R1. The completion engine must calculate replacement ranges that include the leading backslash for all command completions (zero-width cursor and non-empty selections), remove the internal range shift in `applyTextEdit`, interleave hypothetical closures in strict reverse opening (LIFO) order, and require positive prefix evidence for memory candidates.
- R2. `SqliteFormulaStore` must update `formula_records`, `formula_features`, and `formula_fts` atomically in a single transaction on `upsert`, while `SqliteFormulaRetriever` must execute searches via direct SQL joins without shared in-memory instance caching or race hazards.
- R3. Dataset validation must detect PII keywords preceded by underscores or math delimiters, gate `structuralDuplicateOf` reporting to rejected duplicates only, and decouple split-leakage tests from family cap thresholds.
- R4. Dedicated unit tests must be added or updated in each respective package verifying all fixed behaviors, boundary edge cases, and regression risks.
- R5. The complete workspace must compile cleanly, pass all lint and formatting checks, and be validated clean by a post-fix `/ce-code-review` pass.

### Success Criteria
- Zero occurrences of double-backslash candidate insertion on non-empty selections across any completion source.
- Hypothetical closure construction accurately validates nested environments (`{ \begin{matrix} }`) and nested commands (`\sqrt{\frac{...}}`).
- SQLite upserts immediately update FTS5 search results without requiring manual index rebuilds, and concurrent searches across scopes remain fully isolated.
- Formulas with subscripted PII keywords (e.g. `x_{user\_password}`) are rejected, while accepted formulas within structural caps report `structuralDuplicateOf: null`.
- All 19 Vitest test suites (107+ tests) pass with zero failures.
- `scripts/check-format.mjs` and `scripts/check-workspace-lint.mjs` exit cleanly with code 0.
- Post-implementation `/ce-code-review` reports 0 P0 and 0 P1 findings.

### Scope Boundaries

#### In Scope
- `projects/katex_autocomplete/packages/katex-completion-core/src/engine.ts` and `src/engine.test.ts`
- `projects/katex_autocomplete/packages/katex-memory-sqlite/src/index.ts` and `src/sqlite.test.ts`
- `projects/katex_autocomplete/packages/katex-completion-core/src/dataset-validation.ts` and `src/dataset-validation.test.ts`
- Workspace build and verification scripts (`npm test`, `npm run typecheck`, `npm run lint`, `npm run format:check`, `npm run build`, `npm run eval:check`)
- Multi-subagent execution protocol and review verification loop

#### Out of Scope
- Modifications to `packages/katex-language-profile` (profile entries are already stabilized).
- Modifications to SvelteKit playground components (`apps/katex-playground`) or CLI packages.
- Heavy transformer training or cloud Colab dataset ingestion.
- Untracked files (`docs/data/cloud-execution-plan.md`, `AGENTS.md`).

---

## Planning Contract

### Key Technical Decisions

- KTD1. **Disjoint Subagent File Partitioning (session-settled: user-directed — chosen over monolithic single-agent execution: prevents edit collisions and enables clean parallel reasoning).** Three specialized worker subagents are assigned strictly disjoint file sets:
  - Worker 1: `katex-completion-core/src/engine.ts` and `src/engine.test.ts`
  - Worker 2: `katex-memory-sqlite/src/index.ts` and `src/sqlite.test.ts`
  - Worker 3: `katex-completion-core/src/dataset-validation.ts` and `src/dataset-validation.test.ts`
  Because no two subagents edit the same file, they can execute concurrently without file write conflicts or merge collisions.
- KTD2. **Compound Engineering Post-Fix Review Gate with Remediation Loop (session-settled: user-directed — chosen over immediate conclusion: ensures verified compound quality).** Following the orchestrator's verification of the merged changes, a full `/ce-code-review` run is triggered. If any P1/P2 findings surface, a targeted remediation subagent is dispatched to resolve them before final completion.
- KTD3. **Authoritative Replacement Range Normalization.** The replacement range emitted in `candidate.textEdit.range` must be authoritative. Whenever completing a command prefix preceded by an odd number of backslashes, `range.start` includes the backslash (e.g. `start: 0` for `\sq`). The validation-only workaround in `engine.ts` (`effectiveStart = range.start - 1` in `applyTextEdit`) is deleted so that the exact edit sent to the user is what hypothetical validation tests.
- KTD4. **Strict LIFO Hypothetical Closure Generation.** Instead of closing all groups before any environments, `buildHypotheticalClosures` in `engine.ts` sorts open tokens (open groups from `analysis.openGroups` and open environments from `analysis.environmentStack`) by their opening index (`start` offset) descending. The closure suffix is constructed by closing the most recently opened structure first, appending argument expectation placeholders (`{}`) only to the active command context.
- KTD5. **Stateless SQLite Scoped Searches via SQL JOINs.** In `packages/katex-memory-sqlite/src/index.ts`, `SqliteFormulaRetriever` eliminates `#memoryStore` and `#memoryRetriever` instance fields. Searches execute a SQL query joining `formula_records` and `formula_fts` directly with scope constraints (`r.scope_kind = ? AND r.scope_id = ?`). The joined records are scored using a transient scoring helper without caching across queries, preventing concurrency leaks and memory bloat.

### High-Level Technical Design

```mermaid
flowchart TD
    subgraph Orchestrator [Parent Orchestrator Turn 1]
        A["Load Execution Plan & Verify Clean Baseline"] --> B["Dispatch 3 Concurrent Subagents"]
    end

    subgraph ConcurrentExecution [Parallel Subagent Execution]
        B --> C["Worker 1: Completion Engine<br/>engine.ts & engine.test.ts<br/>(#3, #4, #5, #10)"]
        B --> D["Worker 2: SQLite Memory<br/>sqlite/src/index.ts & sqlite.test.ts<br/>(#6, #7, #8, #11)"]
        B --> E["Worker 3: Dataset Validation<br/>dataset-validation.ts & .test.ts<br/>(#1, #2, #9)"]
    end

    subgraph OrchestratorIntegration [Parent Orchestrator Turn 2]
        C --> F["Collect Worker 1, 2, 3 Results"]
        D --> F
        E --> F
        F --> G["Workspace Verification Suite<br/>(typecheck, test, format:check, lint, build, eval:check)"]
        G --> H["Trigger ce-code-review Gate"]
    end

    subgraph ReviewLoop [Review & Remediation Loop]
        H --> I{"Review Status?"}
        I -->|"P1/P2 Findings"| J["Targeted Remediation Subagent"]
        J --> G
        I -->|"Clean / No Blockers"| K["Done: Output Summary & Close"]
    end
```

### Assumptions
- Subagents inherit standard write tools (`write_file`, `edit_file`, `read_file`, `run_command`).
- Running subagents concurrently on separate files avoids git merge conflicts because git tracking operates on files independently in the shared working tree.
- `better-sqlite3` supports transactions via `db.transaction(...)` synchronously.
- Workspace npm packages are linked via npm monorepo workspaces and composite TypeScript configs.

### Sequencing & Subagent Orchestration Protocol

1. **Step 1 (Parallel Dispatch):** The parent orchestrator launches three worker subagents concurrently using `invoke_subagent`, providing each worker with its specific findings, target files, acceptance criteria, and package test command.
2. **Step 2 (Worker Execution & Local Verification):**
   - Each worker performs targeted edits on its assigned files.
   - Each worker runs its unit tests locally (e.g. `npx vitest run <file>` or `npm test`).
   - Each worker verifies zero trailing whitespace and trailing newline compliance per `check-format.mjs`.
   - Each worker finishes and reports its changes.
3. **Step 3 (Orchestrator Integration & Full Verification):**
   - The parent terminates all worker subagents.
   - The parent executes the full workspace check suite:
     - `npm run typecheck`
     - `npm test` (all 19 test suites)
     - `npm run format:check`
     - `npm run lint`
     - `npm run build`
     - `npm run eval:check`
4. **Step 4 (Compound Review Gate):**
   - The parent invokes `/ce-code-review` on the working tree.
   - If findings remain, loop through Step 2 with a targeted remediation agent.
   - If 0 actionable findings, report final success.

---

## Implementation Units

### U1. Completion Engine Replacement Normalization and LIFO Closures

- **Goal:** Correct replacement range normalization for non-empty command selections, eliminate the `applyTextEdit` workaround, implement strict LIFO nested closure ordering, filter memory candidates by prefix evidence, and add unclosed environment unit tests.
- **Requirements:** R1, R4.
- **Dependencies:** None.
- **Files:**
  - `projects/katex_autocomplete/packages/katex-completion-core/src/engine.ts`
  - `projects/katex_autocomplete/packages/katex-completion-core/src/engine.test.ts`
- **Approach:**
  1. In `engine.ts` (`makeProfileCandidates` and `makeRetrievalCandidates`):
     - Replace ad-hoc prefix slicing with a helper that inspects the preceding characters of the selection. If `request.source` has an odd number of backslashes immediately preceding the selection, set `replacementRange.start = selection.start - 1` (or token start - 1) so the leading `\` is replaced by `\command{}`.
     - For non-empty selections where user selects e.g. `sq` after `\`, normalize replacement range to `{ start: 0, end: 3 }` instead of `{ start: 1, end: 3 }`.
  2. In `engine.ts` (`applyTextEdit`):
     - Remove the `effectiveStart = range.start - 1` adjustment. The range supplied by `candidate.textEdit.range` must be applied literally.
  3. In `engine.ts` (`buildHypotheticalClosures`):
     - Collect all unclosed structural elements with their opening position: open groups from `analysis.openGroups` and open environments from `analysis.environmentStack`.
     - Sort all unclosed elements descending by their opening offset (`start` position).
     - Construct `suffix` in strict LIFO order: close the most recently opened element first (if group, append `}` or `]`; if environment, append ` \end{${name}}`).
     - Attach script placeholders (`{}`) and command argument placeholders (`{}`) to their specific opening command scope rather than globally appending at the end.
  4. In `engine.ts` (`makeRetrievalCandidates`):
     - Filter retrieval hits to require `(hit.evidence.prefix ?? 0) > 0` before emitting candidates. Ensure zero candidates are generated when no prefix match exists.
  5. In `engine.test.ts`:
     - Update line 18 where replacement range on `\sq` was asserted as `{ start: 1, end: 3 }` to assert `{ start: 0, end: 3 }`.
     - Add test completing non-empty selection `\sq` with selection `{ start: 1, end: 3 }` ensuring `candidate.textEdit.range` is `{ start: 0, end: 3 }` and `newText` is `\sqrt{}` (no double backslash).
     - Add test completing inside nested commands and environments: `{ \begin{matrix} a & \al` -> completes `\alpha` with valid closures `\end{matrix} }`.
     - Add test verifying memory completion abstains on `\unknowncommand` when retriever returns hits with `hit.evidence.prefix === 0`.
- **Patterns to follow:**
  - `withOptionalProperty` helper for optional object fields.
  - Strict ESM imports with `.js` extensions.
  - No trailing whitespace; single trailing newline.
- **Test Scenarios:**
  - Happy path: Cursor at end of `\sq` completes `\sqrt{}` with range `{ start: 0, end: 3 }`.
  - Edge case (non-empty selection): User highlights `sq` in `\sq` (selection 1..3); engine emits range `{ start: 0, end: 3 }` and `newText: "\\sqrt{}"`.
  - Edge case (double backslash row break): `\\sq` followed by cursor only replaces `\sq` (range start 1..4), preserving the first row-break backslash.
  - Happy path (nested environment): Completing `\al` inside `{ \begin{matrix} 1 & \al` generates closure `\end{matrix} }` and validates hypothetically without KaTeX parse error.
  - Error/Abstention path: Memory search with hits where `hit.evidence.prefix === 0` emits zero candidates.
- **Verification:**
  - `npx vitest run packages/katex-completion-core/src/engine.test.ts` passes with 100% success.
  - `node scripts/check-format.mjs` reports clean on `engine.ts` and `engine.test.ts`.

---

### U2. SQLite Memory Store Upsert Synchronization, Stateless Scoped Search, and FTS5 Test Suite

- **Goal:** Make `SqliteFormulaStore.upsert` transactionally update records, features, and FTS5; eliminate shared mutable state and concurrency races in `SqliteFormulaRetriever`; query FTS5 joined with records by scope; expand unit tests for multi-token FTS, non-alphanumeric queries, and scope isolation.
- **Requirements:** R2, R4.
- **Dependencies:** None.
- **Files:**
  - `projects/katex_autocomplete/packages/katex-memory-sqlite/src/index.ts`
  - `projects/katex_autocomplete/packages/katex-memory-sqlite/src/sqlite.test.ts`
- **Approach:**
  1. In `packages/katex-memory-sqlite/src/index.ts` (`SqliteFormulaStore.upsert`):
     - Wrap in a transaction `this.#database.transaction(...)`:
       a. Execute `INSERT INTO formula_records ... ON CONFLICT(id) DO UPDATE ...`.
       b. Compute features via `deriveFormulaFeatures(record)`.
       c. Upsert into `formula_features`.
       d. Sync `formula_fts`: delete any existing row with `record_id = record.id`, then insert `(record.id, features.normalizedSource, features.tokens.join(" "))`.
  2. In `packages/katex-memory-sqlite/src/index.ts` (`SqliteFormulaRetriever`):
     - Remove `#memoryStore` and `#memoryRetriever` instance fields.
     - In `search(query)`:
       - If `query.scope` has no records, or FTS query produces 0 candidates, return `[]` immediately without invoking any in-memory fallback store.
       - Construct SQL query joining `formula_records r` and `formula_fts f ON f.record_id = r.id`:
         ```sql
         SELECT r.*
         FROM formula_records r
         JOIN formula_fts f ON f.record_id = r.id
         WHERE r.scope_kind = ? AND r.scope_id = ? AND formula_fts MATCH ?
         ```
       - Bind `query.scope.kind`, `query.scope.id`, and sanitized FTS tokens.
       - If no search text/tokens are provided, select records directly from `formula_records` for that scope.
       - Score the resulting records using a per-query local `InMemoryFormulaRetriever` instance or direct scoring function.
  3. In `packages/katex-memory-sqlite/src/index.ts` (`SqliteFeedbackStore.record`):
     - Update `formula_records` directly via SQL `UPDATE formula_records SET usage_count = COALESCE(usage_count, 0) + 1, updated_at = ? WHERE id = ?`.
  4. In `packages/katex-memory-sqlite/src/sqlite.test.ts`:
     - Add test verifying `upsert` immediately makes the formula searchable in FTS without calling `rebuild`.
     - Add test verifying updating an existing formula via `upsert` updates its tokens in FTS.
     - Add test verifying deleting a formula via `remove` deletes its FTS entry.
     - Add test verifying cross-scope isolation (querying Scope A never returns records stored in Scope B even when FTS tokens match).
     - Add test verifying empty scope / empty result search returns `[]` without error or stale memory leakage.
     - Add test verifying multi-token queries and non-alphanumeric punctuation queries in FTS.
- **Patterns to follow:**
  - `better-sqlite3` prepared statements and `.transaction()` helper.
  - Strict ESM imports with `.js` extensions.
  - No trailing whitespace; single trailing newline.
- **Test Scenarios:**
  - Happy path (upsert sync): Insert record via `store.upsert(record)`, immediately call `retriever.search({ scope, prefix: "..." })` -> record is returned.
  - Happy path (update sync): Upsert record with new source -> old tokens no longer match; new tokens match.
  - Edge case (empty scope): Search non-existent scope -> returns `[]`.
  - Edge case (cross-scope isolation): Record exists in Scope A with token `alpha`. Search Scope B for `alpha` -> returns `[]`.
  - Edge case (punctuation/multi-token): Search for `\frac{1}{2}` -> sanitized and searched without SQLite syntax error.
  - Integration (concurrency): Two asynchronous searches on different scopes executed simultaneously with `Promise.all` return their respective records without state crossover.
- **Verification:**
  - `npx vitest run packages/katex-memory-sqlite/src/sqlite.test.ts` passes with all new test cases.
  - `node scripts/check-format.mjs` reports clean on SQLite package files.

---

### U3. Dataset Validation PII Delimiters, Structural Duplicate Gating, and Test Decoupling

- **Goal:** Update PII regex word-boundary matching to catch snake_case and math subscript delimiters, populate `structuralDuplicateOf` only on rejected duplicates, and decouple split leakage assertions from family cap limits in test suites.
- **Requirements:** R3, R4.
- **Dependencies:** None.
- **Files:**
  - `projects/katex_autocomplete/packages/katex-completion-core/src/dataset-validation.ts`
  - `projects/katex_autocomplete/packages/katex-completion-core/src/dataset-validation.test.ts`
- **Approach:**
  1. In `packages/katex-completion-core/src/dataset-validation.ts`:
     - Update `PERSONAL_FORMULA_SIGNAL_PATTERN` and `PERSONAL_CONTEXT_SIGNAL_PATTERN`:
       - Replace leading `\b` with `(?:^|[^A-Za-z0-9])` (or lookbehind `(?<![A-Za-z0-9])`) so keywords following `_` or `\_` (such as `base\_salary`, `user_password`, `emp_salary`) trigger match.
       - Ensure trailing boundary uses `(?![A-Za-z0-9])` or `(?:$|[^A-Za-z0-9])`.
     - In `EMAIL_OR_PHONE_PATTERN`:
       - Ensure phone number pattern matches numbers prefixed with `+` without requiring a preceding word character.
     - In structural duplicate tracking:
       - Set `structuralDuplicateOf = (hasSplitLeakage || exceedsFamilyCap) ? (structuralDuplicate?.id ?? null) : null;`
       - Ensure that accepted records within the allowable family cap (`exceedsFamilyCap === false` and `hasSplitLeakage === false`) carry `structuralDuplicateOf: null`.
  2. In `packages/katex-completion-core/src/dataset-validation.test.ts`:
     - In split leakage test:
       - Validate `leakedSplit` when `count < maxPerStructuralFamily` (e.g. set `maxPerStructuralFamily: 3` or insert `leakedSplit` as the 2nd record), asserting that rejection reason is strictly `"duplicate-structural"` and diagnostic code is `"dataset-structural-split-leakage"`.
       - Add separate test case verifying `exceedsFamilyCap` when count reaches `maxPerStructuralFamily` in the same split.
     - Add test verifying formulas with snake_case and subscripted PII keywords (e.g. `x_{user\_password}`, `base_salary`) are rejected with `"personal-data-signal"`.
     - Add test verifying accepted multi-sample family variants have `structuralDuplicateOf: null`.
- **Patterns to follow:**
  - Immutable validation diagnostics and result objects.
  - Strict ESM imports with `.js` extensions.
  - No trailing whitespace; single trailing newline.
- **Test Scenarios:**
  - Happy path (PII detection): Formulas containing `\text{user_password}`, `x_{emp\_salary}`, or `+1-555-555-5555` are rejected with `rejectionReasons: ["personal-data-signal"]`.
  - Edge case (benign math words): Math formulas with variable `p` or standard functions are not falsely flagged.
  - Happy path (structural duplicate gating): 2nd formula within same split under cap is accepted with `structuralDuplicateOf: null`.
  - Error path (split leakage): Formula identical in structural family to a `train` record submitted in `test` split is rejected with diagnostic code `"dataset-structural-split-leakage"` and `structuralDuplicateOf` matching the first record's ID.
  - Error path (family cap): 3rd formula in same split exceeding `maxPerStructuralFamily: 2` is rejected for family cap.
- **Verification:**
  - `npx vitest run packages/katex-completion-core/src/dataset-validation.test.ts` passes with all tests green.
  - `node scripts/check-format.mjs` reports clean on dataset validation files.

---

### U4. Parent Orchestrator Multi-Package Integration and Workspace Verification

- **Goal:** Integrate all subagent changes into a unified working tree, run workspace compilation, execute the full test suite (19 test files, 107+ tests), verify format/lint invariants, and rebuild packages.
- **Requirements:** R4, R5.
- **Dependencies:** U1, U2, U3.
- **Files:**
  - All workspace packages under `projects/katex_autocomplete/`
- **Approach:**
  1. Once Subagents 1, 2, and 3 report completion, terminate subagent instances.
  2. From `projects/katex_autocomplete`, run:
     - `npm run typecheck` to verify composite TypeScript project references across all packages.
     - `npm test` to run all 19 test files.
     - `npm run format:check` to ensure no trailing whitespace or missing newlines were introduced.
     - `npm run lint` to verify package versions, exports, and profile invariants.
     - `npm run build` to compile TypeScript to `dist/`.
     - `npm run eval:check` to ensure completion evaluation metrics remain intact.
     - `npm run smoke:adapters` to verify CLI, LSP, and Playground integration points.
- **Patterns to follow:**
  - Standard npm monorepo build and test lifecycle scripts.
- **Test Scenarios:**
  - All 19 Vitest test suites report 0 failures.
  - TypeScript project references compile with 0 diagnostic errors.
  - Formatting check exits with code 0.
- **Verification:**
  - Command outputs of all verification commands return exit code 0.

---

### U5. Compound Engineering Code Review Verification Gate & Remediation Loop

- **Goal:** Run `/ce-code-review` on the working tree to verify that the 11 findings are resolved and no regressions were introduced. If new findings emerge, run a targeted remediation pass.
- **Requirements:** R5.
- **Dependencies:** U4.
- **Files:**
  - Changed files across working tree
- **Approach:**
  1. Invoke the Compound Engineering review workflow (`ce-code-review`).
  2. Parse the review synthesis and validator output.
  3. If 0 P0 and 0 P1 findings are reported, the review passes.
  4. If any actionable P1/P2 findings are identified:
     - Dispatch a targeted remediation subagent scoped to the specific finding.
     - Re-run U4 verification suite.
     - Re-run review gate until certified clean.
- **Patterns to follow:**
  - Compound Engineering automated review standards and validator pass.
- **Test Scenarios:**
  - Post-fix review produces verdict: `Ready` or `Ready with fixes: 0 P1, 0 P0`.
- **Verification:**
  - `ce-code-review` report confirms all 11 prior findings resolved without new regressions.

---

## Verification Contract

Run the following commands from `projects/katex_autocomplete`:

```bash
# 1. Typecheck across composite project references
npm run typecheck

# 2. Run all unit and integration test suites (19 suites, 107+ tests)
npm test

# 3. Verify format invariants (no trailing whitespace, single trailing newline)
npm run format:check

# 4. Run workspace linting rules
npm run lint

# 5. Build all packages to dist/
npm run build

# 6. Verify Phase 5 completion evaluation report
npm run eval:check

# 7. Smoke check all host adapters
npm run smoke:adapters
```

### Quality Gates
- **Gate 1 (Compilation):** `npm run typecheck` exits with code 0 and zero TypeScript errors.
- **Gate 2 (Unit Testing):** `npm test` runs 19 test files with 100% passing tests.
- **Gate 3 (Standards & Formatting):** `npm run format:check` and `npm run lint` exit with code 0.
- **Gate 4 (Evaluation & Adapters):** `npm run eval:check` and `npm run smoke:adapters` exit with code 0.
- **Gate 5 (Compound Engineering Review):** `/ce-code-review` reports zero unaddressed P0 or P1 findings.

---

## Definition of Done

- [ ] All 11 code review findings (#1 through #11) are resolved across `engine.ts`, `packages/katex-memory-sqlite/src/index.ts`, and `dataset-validation.ts`.
- [ ] No double-backslash insertions occur on non-empty selections in the completion engine.
- [ ] Nested environments and commands hypothetically validate with correct reverse opening (LIFO) closures.
- [ ] SQLite formula upserts transactionally sync `formula_records`, `formula_features`, and `formula_fts`.
- [ ] SQLite search queries are executed via direct SQL joins with scope filtering, and shared retriever state is eliminated.
- [ ] PII regex filters properly handle snake_case and underscore-preceded words in math formulas.
- [ ] Accepted records within structural-family caps report `structuralDuplicateOf: null`.
- [ ] Comprehensive unit tests for all changed behaviors are implemented in `engine.test.ts`, `sqlite.test.ts`, and `dataset-validation.test.ts`.
- [ ] `npm run typecheck`, `npm test`, `npm run format:check`, `npm run lint`, `npm run build`, and `npm run eval:check` pass cleanly.
- [ ] `/ce-code-review` executes and certifies the working tree.
