import unittest
from schedule import schedule

def node(i,state="pending",deps=()):
    return dict(id=i,kind="browser",state=state,depends_on=list(deps),attempts=int(state in ("active","completed")),receipt="stage_gate" if state=="completed" else None)

class ScheduleTests(unittest.TestCase):
    def run_graph(self,*nodes):return schedule({"revision":7,"nodes":list(nodes)})
    def test_start_only_ready(self):self.assertEqual(self.run_graph(node(0,"completed"),node(1,deps=[0]))["node_id"],1)
    def test_resume(self):self.assertEqual(self.run_graph(node(0,"active"),node(1,deps=[0]))["kind"],"resume")
    def test_no_invented_completion(self):
        r=self.run_graph(node(0,"completed"));self.assertEqual(r["kind"],"review");self.assertFalse(r["task_verified"]);self.assertEqual(r["revision"],7)
    def test_stopped(self):self.assertEqual(self.run_graph(node(0,"failed"),node(1,"active"))["kind"],"stop")
    def test_ambiguous(self):self.assertEqual(self.run_graph(node(0,"active"),node(1,"active"))["kind"],"ambiguous")
    def test_multiple_ready_nodes_fail_closed(self):
        self.assertEqual(self.run_graph(node(0),node(1))["kind"],"ambiguous")
    def test_recovery_route_preserves_completed_receipt(self):
        first=node(0,"completed")
        parent=node(1,deps=[0,4]);parent["attempts"]=1
        verify=dict(node(2,deps=[1]),kind="verification")
        observe=dict(node(3,deps=[0]),kind="observation")
        recover=dict(node(4,deps=[0,3]),kind="recovery")
        self.assertEqual(self.run_graph(first,parent,verify,observe,recover)["node_id"],3)
        observe.update(state="completed",attempts=1,receipt="native_observation")
        self.assertEqual(self.run_graph(first,parent,verify,observe,recover)["node_id"],4)
        recover.update(state="completed",attempts=1,receipt="observed_progress")
        self.assertEqual(self.run_graph(first,parent,verify,observe,recover)["node_id"],1)
        self.assertEqual(first["receipt"],"stage_gate")
    def test_recovery_cannot_skip_observation_receipt(self):
        observe=dict(node(0),kind="observation")
        recover=dict(node(1,"active",[0]),kind="recovery")
        with self.assertRaises(ValueError):self.run_graph(observe,recover)
    def test_invalid_graph(self):
        with self.assertRaises(ValueError):self.run_graph(node(0,"active",[1]),node(1))
