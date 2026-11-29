'use strict';
const test=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const {asksSpecificRecommendation,substantiveRecommendationPassage}=
  require('./e2e/specific-recommendation-evidence.cjs');
const harness=fs.readFileSync(path.join(__dirname,'e2e/lucia-unfamiliar-source-acceptance.cjs'),'utf8');
test('concrete recommendation gate rejects observed web.dev title and navigation citations',()=>{
  const goal='Visit https://web.dev/learn/accessibility and report one specific recommendation from the guide.';
  assert.equal(asksSpecificRecommendation(goal),true);
  assert.equal(substantiveRecommendationPassage('Read the announcement. Learn Accessibility An evergreen accessibility course and reference to level up your web development.'),false);
  assert.equal(substantiveRecommendationPassage('Skip to main content Resources Discover Baseline How to use Baseline Blog Case Studies Resources AI Privacy Accessibility HTML Images Responsive Design Forms PWA CSS Performance Testing JavaScript Modern Web Guidance is now'),false);
});
test('specific actionable quotes can still satisfy independently observed evidence',()=>{
  assert.equal(substantiveRecommendationPassage('Images must have text alternatives that describe the information or function represented by them.'),true);
  assert.equal(substantiveRecommendationPassage('For accessibility, give people clear labels on interactive controls so they can understand each control.'),true);
  assert.equal(substantiveRecommendationPassage('Accessibility guidance must use semantic HTML elements so assistive technology identifies controls and page structure.'),true);
  assert.equal(asksSpecificRecommendation('Compare two methods and explain their return values.'),false);
});
test('native live research acceptance refuses empty or nonactionable findings',()=>{
  assert.match(harness,/recommendationEvidence=!asksSpecificRecommendation\(goal\)/);
  assert.match(harness,/findings\.every\(f=>substantiveRecommendationPassage\(f.quote\)\)/);
  assert.match(harness,/&&recommendationEvidence/);
});
