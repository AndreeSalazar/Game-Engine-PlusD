"""Pruebas del perfil sin iniciar Blender."""
import json
from pathlib import Path
import unittest

from rasgos import NUEVOS, labios, validar


class Rasgos(unittest.TestCase):
    def test_perfil(self):
        cfg = json.loads(Path(__file__).with_name("perfil.json").read_text(encoding="utf8"))
        validar(cfg)
        for bad in (-.01, 1.1, True, "1", None, float("nan"), float("inf")):
            with self.subTest(valor=bad), self.assertRaises(ValueError):
                validar(dict(cfg, labios=bad))
        with self.assertRaises(ValueError):
            validar(dict(cfg, height_m=1.65))

    def test_simetria(self):
        for fn in NUEVOS.values():
            for x in (.009, .023, .042):
                a, b, c = fn(x, -.121, 1.518)
                self.assertEqual(fn(-x, -.121, 1.518), (-a, b, c))

    def test_labios_sin_inversion(self):
        z = [1.509+i*.0001 for i in range(201)]
        for x in (0, .01, .02):
            for y in (-.134, -.125):
                out = [v+labios(x, y, v)[2] for v in z]
                self.assertTrue(all(a < b for a,b in zip(out, out[1:])))
                self.assertLess(out[115]-out[90], z[115]-z[90])

    def test_alejados_del_ojo(self):
        for fn in NUEVOS.values():
            self.assertLess(max(map(abs, fn(.034, -.1, 1.589))), .00015)


if __name__ == "__main__":
    unittest.main()
