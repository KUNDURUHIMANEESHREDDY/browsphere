import unittest
from audit import audit

def node(i,kind,state,deps=(),receipt=None):
    return dict(id=i,kind=kind,state=state,depends_on=list(deps),receipt=receipt,attempts=int(state in ("completed","active")))

class AuditTests(unittest.TestCase):
    def test_resume_receipts_without_replaying_actions(self):
        graph={"nodes":[node(0,"browser","completed",receipt="stage_gate"),node(1,"observation","completed",[0],"native_observation"),node(2,"recovery","active",[1]),node(3,"verification","pending",[2])]}
        r=audit(graph);self.assertEqual(r["accepted_completed"],[0,1]);self.assertGreaterEqual(r["checkpoint_resumes"],1);self.assertEqual(r["active"],[2]);self.assertFalse(r["task_verified"]);self.assertFalse(r["all_nodes_have_receipts"])
    def test_pending_ready_not_completed(self):
        r=audit({"nodes":[node(0,"browser","pending")]});self.assertEqual(r["ready_pending"],[0]);self.assertFalse(r["all_nodes_have_receipts"])
    def test_wrong_receipt_rejected(self):
        with self.assertRaises(ValueError):audit({"nodes":[node(0,"browser","completed",receipt="final_report")]})
    def test_cycle_rejected(self):
        with self.assertRaises(ValueError):audit({"nodes":[node(0,"browser","pending",[1]),node(1,"browser","pending",[0])]})
    def test_unmet_dependency_rejected(self):
        with self.assertRaises(ValueError):audit({"nodes":[node(0,"browser","pending"),node(1,"verification","completed",[0],"final_report")]})
    def test_complete_graph_does_not_certify_task(self):
        r=audit({"nodes":[node(0,"browser","completed",receipt="stage_gate"),node(1,"verification","completed",[0],"final_report")]});self.assertTrue(r["all_nodes_have_receipts"]);self.assertFalse(r["task_verified"])
if __name__=="__main__":unittest.main()
