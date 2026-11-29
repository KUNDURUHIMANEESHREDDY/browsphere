import unittest
from proposal import normalize_click

class ProposalTests(unittest.TestCase):
    def setUp(self):self.nodes=[dict(node_id="actual-1",tag="a",role="link",label="Observed reference",is_sensitive=False,is_submit=False)]
    def test_exact_index(self):self.assertEqual(normalize_click({"click":{"index":1}},self.nodes)["node_id"],"actual-1")
    def test_reject_other_shapes(self):
        for bad in ({"click":{"index":0}},{"click":{"index":2}},{"click":{"index":"1"}},{"click":{"index":True}},{"click":{"index":1,"coordinate_x":10}},{"click":{"index":1},"navigate":{}},{"execute_python":"pass"}):
            with self.subTest(bad=bad),self.assertRaises(ValueError):normalize_click(bad,self.nodes)
    def test_sensitive_submit_nonlink_and_duplicate(self):
        for nodes in ([dict(self.nodes[0],is_sensitive=True)],[dict(self.nodes[0],is_submit=True)],[dict(self.nodes[0],tag="button")],self.nodes*2):
            with self.assertRaises(ValueError):normalize_click({"click":{"index":1}},nodes)
