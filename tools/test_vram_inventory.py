import unittest
from vram_inventory import analyze

def event(seq,event,memory,**kwargs):
    row={"seq":str(seq),"event":event,"device":"D","memory":memory,
         "resource_kind":"-","resource":"0","bytes":"0","heap":"0","flags":"0"}
    row.update({k:str(v) for k,v in kwargs.items()})
    return row

class InventoryTests(unittest.TestCase):
    def test_independent_peaks_and_handle_reuse(self):
        rows=[
            event(1,"alloc","A",bytes=1024,flags=1),
            event(2,"bind","A",resource_kind="image",resource=9),
            event(3,"alloc","B",bytes=512,flags=6,heap=1),
            event(4,"bind","B",resource_kind="buffer",resource=10),
            event(5,"map","B",bytes=500),
            event(6,"unmap","B"),
            event(7,"free","B"),
            event(8,"alloc","B",bytes=256,flags=7,heap=2),
            event(9,"bind","B",resource_kind="buffer",resource=11),
            event(10,"free","A"),
            event(11,"free","B"),
        ]
        result=analyze(rows)
        self.assertEqual(result["peak_local_bytes"],1280)
        self.assertEqual(result["peak_all_traced_bytes"],1536)
        self.assertEqual(result["at_local_peak_by_kind_bytes"],{"image":1024,"buffer":256})
        self.assertEqual(result["mapped_range_bytes"],500)
        self.assertEqual(result["freed"],3)
        self.assertEqual(result["live_bytes_end"],0)
    def test_rejects_double_free_and_gap(self):
        with self.assertRaises(ValueError):
            analyze([event(1,"alloc","A",bytes=4),event(2,"free","A"),event(3,"free","A")])
        with self.assertRaises(ValueError):
            analyze([event(2,"alloc","A",bytes=4)])
    def test_bind_after_peak_is_attributed(self):
        r=analyze([event(1,"alloc","A",bytes=64,flags=1),event(2,"bind","A",resource_kind="image",resource=1),event(3,"free","A")])
        self.assertEqual(r["at_local_peak_by_kind_bytes"],{"image":64})

if __name__=="__main__":
    unittest.main()
