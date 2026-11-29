'use strict';
// A citation to a title or navigation list does not establish a concrete
// recommendation. Independent from the native Rust source-bound verifier.
const guidanceWords=new Set(['must','should','ensure','avoid','provide','providing','include','give','add','label','describe','test','prefer','required','requires','need','needs','recommend']);
const openingActions=new Set(['use','make','set','choose']);
function asksSpecificRecommendation(goal){
  return /\brecommendations?\b/i.test(String(goal))&&
    /\b(one|specific|concrete|actionable)\b/i.test(String(goal));
}
function substantiveRecommendationPassage(quote){
  return String(quote||'').toLowerCase().split(/[.!?\r\n]+/).some(sentence=>{
    const words=sentence.match(/[a-z0-9]+/g)||[];
    return words.length>=8&&(words.some(word=>guidanceWords.has(word))||
      openingActions.has(words[0]));
  });
}
module.exports={asksSpecificRecommendation,substantiveRecommendationPassage};
