import {test} from 'node:test';
import assert from 'node:assert/strict';
import {runTeamProfile} from '../scripts/tests/team-convergence.mjs';
test('separate worktrees converge only by fresh whole-candidate Native/Wasm qualification, retaining rules and unrelated work',()=>{
 const result=runTeamProfile();assert.equal(result.result,'TEAM_CONVERGENCE_PASS');assert.equal(result.positive.exact_retries,4);assert.equal(result.positive.stale_rejected,true);assert.equal(result.positive.rebind_rejected,true);assert.equal(result.conflict.combined_rule_rejected,true);assert.equal(result.conflict.no_effects,true);assert.equal(result.model_benchmark,false);
 assert.equal(result.composition.two_modules_accepted,true);assert.equal(result.composition.wrong_combination_rejected,true);assert.equal(result.composition.old_view_refused,true);assert.equal(result.composition.independent_behavioral_proofs,false);assert.equal(result.composition.incremental_proof_reuse,false);
});
