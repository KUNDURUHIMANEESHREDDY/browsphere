import json,subprocess,sys,unittest
from pathlib import Path
from tactic import choose_tactic
from worker import dispatch
ROOT=Path(__file__).resolve().parent

def payload(page,choices):return {'revision':7,'page_kind':page,'choices':choices}
class TacticTests(unittest.TestCase):
    def test_page_specific_routes(self):
        self.assertEqual(choose_tactic(payload('search_form',['control','model','page']))['tactic'],'page')
        self.assertEqual(choose_tactic(payload('documentation',['page','control','model']))['tactic'],'control')
        self.assertEqual(choose_tactic(payload('unknown',['control','model']))['tactic'],'model')
    def test_fallback_excludes_failed_model(self):
        self.assertEqual(choose_tactic(payload('unknown',['control','page']))['tactic'],'control')
    def test_blocked_and_no_choices(self):
        for kind in ('blocked','dialog','loading'):
            self.assertIsNone(choose_tactic(payload(kind,['model','control']))['tactic'])
        self.assertIsNone(choose_tactic(payload('article',[]))['tactic'])
    def test_no_unknown_authority_or_duplicate(self):
        for choices in (['submit'],['model','model']):
            with self.assertRaises(ValueError):choose_tactic(payload('article',choices))
        self.assertFalse(choose_tactic(payload('article',['control']))['task_verified'])
    def test_worker_multiple_requests(self):
        requests=[{'id':i,'op':'tactic','payload':payload('unknown',['control'])} for i in (1,2,3)]
        p=subprocess.run([sys.executable,'-I','-B',str(ROOT/'worker.py')],input=''.join(json.dumps(r)+'\n' for r in requests),text=True,capture_output=True,timeout=12)
        self.assertEqual(p.returncode,0,p.stderr)
        replies=[json.loads(l) for l in p.stdout.splitlines()]
        self.assertEqual([r['id'] for r in replies],[1,2,3])
        self.assertTrue(all(r['result']['tactic']=='control' for r in replies))
    def test_unknown_operation_and_out_of_order(self):
        with self.assertRaises(ValueError):dispatch({'id':1,'op':'execute','payload':{}})
        p=subprocess.run([sys.executable,'-I','-B',str(ROOT/'worker.py')],input=json.dumps({'id':2,'op':'tactic','payload':payload('unknown',['model'])})+'\n',text=True,capture_output=True,timeout=12)
        self.assertNotEqual(p.returncode,0)
        self.assertEqual(p.stdout,'')
