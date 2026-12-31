"""Essai de laboratoire uniquement. Aucune correction activée dans le moteur."""
from math import isclose


def check():
    # Deux positions de la planète sur deux photosites voisins. Le premier
    # photosite a un fort courant d'obscurité, le second une réponse différente.
    dark = [0.09, 0.01]
    flat = [0.8, 1.2]
    offsets = [(0.4, 0.7), (0.7, 0.4)]
    raw = [[d+f*v for d,f,v in zip(dark,flat,scene)] for scene in offsets]

    def error(correct):
        return max(abs(correct(frame,i)-scene[i])
                   for frame,scene in zip(raw,offsets) for i in range(2))

    before = error(lambda frame,i:(frame[i]-dark[i])/flat[i])
    reversed_order = error(lambda frame,i:frame[i]/flat[i]-dark[i])
    after_shift = error(lambda frame,i:(frame[i]-dark[1-i])/flat[1-i])
    assert isclose(before,0,abs_tol=1e-12)
    assert reversed_order > 0.01 and after_shift > 0.1
    print("Écart maximal",before,"ordre inversé",reversed_order,"carte décalée",after_shift)


if __name__ == "__main__":
    check()
