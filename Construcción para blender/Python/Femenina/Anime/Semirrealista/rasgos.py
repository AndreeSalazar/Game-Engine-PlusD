"""Desplazamientos locales en metros para la base femenina CC0 1.4.1."""
from math import exp, isfinite

VERSION = "0.3"
ORIGINALES = ("ojos", "nariz", "mandibula")


def pomulos(x, y, z):
    peso = exp(-((abs(x)-.045)/.023)**2 - ((y+.092)/.037)**2 - ((z-1.554)/.018)**2)
    return .045*x*peso, -.005*peso, .003*peso


def menton(x, y, z):
    peso = exp(-(x/.035)**2 - ((y+.105)/.042)**2 - ((z-1.484)/.023)**2)
    return -.18*x*peso, -.004*peso, .007*peso


def labios(x, y, z):
    # Comprimir respecto al plano de contacto sin invertir el orden vertical.
    dz = z-1.5192
    peso = exp(-(x/.022)**4 - ((y+.13)/.015)**4 - (dz/.006)**2)
    return 0., -.001*peso, -.90*dz*peso


def comisuras(x, y, z):
    peso = exp(-((abs(x)-.021)/.009)**2 - ((y+.121)/.019)**2 - ((z-1.519)/.01)**2)
    return .055*x*peso, .001*peso, .0036*peso


NUEVOS = {f.__name__: f for f in (pomulos, menton, labios, comisuras)}
CONTROLES = (*ORIGINALES, *NUEVOS)


def validar(cfg):
    if (cfg.get("source"), cfg.get("height_m"), cfg.get("corte_m")) != (
        "GEO-body_female_realistic", 1.70, 1.452
    ):
        raise ValueError("La base, escala y corte deben coincidir con la calibración del estudio")
    for nombre in CONTROLES:
        valor = cfg.get(nombre)
        if type(valor) not in (float, int) or not isfinite(valor) or not 0 <= valor <= 1:
            raise ValueError(f"{nombre} debe ser un número entre 0 y 1")
