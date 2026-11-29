'use strict';
const fs = require('node:fs');

function classifyRun(run) {
  if (run.passed === true) return 'passed';
  const status = String(run.final_status || run.status || '');
  if (['resource_blocked', 'admission_failed', 'ui_launch_failed', 'harness_failed'].includes(status)) return status;
  if (run.run_started === false && !run.runId) return 'not_admitted';
  const errors = (Array.isArray(run.errors) ? run.errors : [run.errors || '']).join(' ').toLowerCase();
  if (/requested source destination has not been observed|destination has not been observed/.test(errors))
    return 'destination_not_observed';
  if (/repeat(?:ed|ing)? without changing|actions repeated|no page change|action loop|loop guard/.test(errors))
    return 'action_loop_without_progress';
  if (/verification failed|unsupported claim|not supported by (?:its )?quote/.test(errors))
    return 'evidence_rejected';
  if (status !== 'completed') {
    if ((run.model_actions ?? run.modelActions ?? 0) > 0 &&
        (run.model_progress_actions ?? run.modelProgressActions ?? 0) === 0)
      return 'model_action_without_observed_progress';
    return 'native_task_not_completed';
  }
  if (run.source_path_verified === false || run.sourcePathVerified === false)
    return 'wrong_or_unobserved_destination';
  if ((run.findings ?? 0) === 0) return 'missing_source_evidence';
  if ((run.verified_task ?? run.verifiedTask) === false) return 'independent_verification_incomplete';
  if ((run.model_progress_actions ?? run.modelProgressActions ?? 0) === 0)
    return 'verified_task_without_model_progress';
  if ((run.requires_observed_link_click ?? run.requiresObservedLinkClick) === true &&
      (run.observed_requested_link_clicks ?? run.observedRequestedLinkClicks ?? 0) === 0)
    return 'requested_link_action_unverified';
  return 'other_acceptance_failure';
}

function summarize(report) {
  const categories = {};
  for (const run of report.runs || []) {
    const kind = classifyRun(run);
    categories[kind] = (categories[kind] || 0) + 1;
  }
  return Object.fromEntries(Object.entries(categories).sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])));
}

if (require.main === module) {
  const filenames = process.argv.slice(2);
  if (!filenames.length) {
    console.error('Usage: node tests/e2e/classify-lucia-failures.cjs <report.json> [...]');
    process.exitCode = 2;
  }
  for (const filename of filenames) {
    const report = JSON.parse(fs.readFileSync(filename, 'utf8').replace(/^\uFEFF/, ''));
    console.log(JSON.stringify({report: filename, executed: report.executed, passed: report.passed,
      categories: summarize(report)}, null, 2));
  }
}
module.exports = {classifyRun, summarize};
