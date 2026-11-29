"""Offline gate regressions; use an actual failed native trace when present."""
import copy, importlib.util, json, tempfile, unittest
from pathlib import Path
spec=importlib.util.spec_from_file_location("research_gate",Path(__file__).with_name("check-hackathon-research-gate.py"))
gate=importlib.util.module_from_spec(spec);spec.loader.exec_module(gate)

class ReplayTests(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory();self.addCleanup(self.tmp.cleanup)
        self.path=Path(self.tmp.name)/"results.json"
        self.ev=gate.load_evaluator()
        self.model="qwen3.5:0.8b"
        self.case=dict(next(c for c in self.ev.CASES if c["id"]=="compose-two-sources"),action_model=self.model)
        # Synthetic negative evidence, never counted as a live test or pass.
        self.raw={"pass":False,"checks":{},"task":{"status":"failed","approvalRequired":False,"verified":False,"actions":[],"observations":[]}}
        self.log="LUCIA_RUNTIME_REVISION "+self.ev.REVISION+"\nMODEL_ROUTE local:"+self.model+"\nCOMPLEX_RESEARCH "+json.dumps(self.raw)+"\n"
        self.file=self.path.with_name("compose-two-sources-attempt-1.log");self.file.write_text(self.log,encoding="utf-8")
        status,checks,_,evidence=self.ev.evaluate(self.case,self.log,1)
        self.row=dict(attempt=1,log=self.file.name,status=status,checks=checks,evidence=evidence,exitCode=1)
    def replay(self,row=None,logs=None,evidence=None):
        return gate.replay_attempt(self.path,self.row if row is None else row,self.model,self.ev,set() if logs is None else logs,set() if evidence is None else evidence)
    def test_negative_record_replays(self):
        self.assertEqual(self.replay()[0],"failed")
    def test_missing_original_log(self):
        self.file.unlink()
        with self.assertRaisesRegex(ValueError,"Missing"):self.replay()
    def test_edited_report_cannot_pass(self):
        row=copy.deepcopy(self.row);row["status"]="passed"
        with self.assertRaisesRegex(ValueError,"disagrees"):self.replay(row)
    def test_edited_evidence_rejected(self):
        row=copy.deepcopy(self.row);row["evidence"]["pass"]=True
        with self.assertRaisesRegex(ValueError,"differs"):self.replay(row)
    def test_duplicate_log_rejected(self):
        logs=set();self.replay(logs=logs)
        with self.assertRaisesRegex(ValueError,"Duplicate execution log"):self.replay(logs=logs)
    def test_duplicate_evidence_rejected_even_if_log_differs(self):
        logs=set();evidence=set();self.replay(logs=logs,evidence=evidence)
        self.file.write_text("different preamble\n"+self.log,encoding="utf-8")
        with self.assertRaisesRegex(ValueError,"Duplicate terminal evidence"):self.replay(logs=logs,evidence=evidence)
    def test_wrong_model_rejected(self):
        self.file.write_text(self.log.replace("MODEL_ROUTE local:"+self.model,"MODEL_ROUTE local:gemma3:1b"),encoding="utf-8")
        with self.assertRaisesRegex(ValueError,"model route"):self.replay()
    def test_path_traversal_rejected(self):
        row=dict(self.row,log="../other.log")
        with self.assertRaisesRegex(ValueError,"filename"):self.replay(row)

if __name__=="__main__":unittest.main()
