"""Check the two-factor thin bend directly, separately from the reference's elasticity study."""

from fractions import Fraction
from itertools import product
import math
import struct

from product.reference.archive import identity
from product.reference.comparison import compare_expected

from . import curved, live
from .combination.check import reference
from .generated_frames import generator
from .population import require


def span_margin(start, end, radius):
    return 4 * Fraction(radius) ** 2 - sum((Fraction(y) - Fraction(x)) ** 2 for x, y in zip(start, end, strict=True))


def inputs(arc, direction):
    sec = arc.sec
    values = [*arc.xi, *arc.xj, arc.R, *direction, sec.E, sec.G, sec.A, sec.I, sec.J, arc.k_in, arc.k_out]
    require(arc.shear == "off" and len(values) == 17 and all(map(math.isfinite, values)), "invalid thin element")
    return dict(annular_bits=[int.from_bytes(struct.pack(">d", x), "big") for x in values])


def grid(source, figures, compliance):
    import numpy as np

    params = figures["inputs"]
    elastic = params["E"]
    shear = elastic / (2 * (1 + params["nu"]))
    for radius, ratio in product(params["R_over_D"], params["D_over_t"]):
        section = source.fs.Section(1., 1. / ratio, elastic, shear)
        matrix = np.array(compliance[f"{radius}:{ratio}"]["C"])
        fit = (matrix[5, 5] * elastic * section.I, matrix[4, 4] * elastic * section.I)
        common = source.code_factor(section, radius)
        for angle, (treatment, factors) in product(params["isolated_bend_angles_deg"],
                                                    (("fit", fit), ("code", (common, common)))):
            key = f"R{radius:g}.Dt{ratio}/{angle}/{treatment}"
            arc = source.arc_for(radius, math.radians(angle), section, k_in=factors[0], k_out=factors[1])
            direction = [0., 1., 0.] if angle == 180 else (arc.xi + arc.xj) / 2
            margin = span_margin(arc.xi, arc.xj, radius)
            require(margin < 0 if angle == 180 else margin > 0, "unexpected represented span " + key)
            yield key, inputs(arc, direction), arc, matrix, angle, treatment
    section = source.fs.Section(.3, .02, elastic, shear)
    for i, j in ((1, 1), (3, 3), (7, 2.5)):
        direction = [1., 1., 0.]
        arc = source.fs.Arc([.45, 0., 0.], [0., .45, 0.], .45, direction, section, i, j)
        yield f"quarter-{i}-{j}", inputs(arc, direction), arc, None, 90, "quarter"


def matrices(result):
    import numpy as np

    def unpack(name, size):
        bits = np.array(result[name], dtype=">u8")
        values = bits.view(">f8").astype(float)
        require(values.shape == (size, size) and np.isfinite(values).all(), "invalid bend matrix " + name)
        return values

    axes = unpack("axes", 3)
    transform = np.kron(np.eye(2), axes)
    return transform.T @ unpack("flexibility", 6) @ transform, unpack("stiffness", 12)


def quantities(flexibility, stiffness):
    for i, row in enumerate(flexibility):
        for j, value in enumerate(row):
            unit = (("m/N", "m/(N*m)"), ("rad/N", "rad/(N*m)"))[i >= 3][j >= 3]
            yield curved.row(f"F[{i},{j}]", "flexibility:" + unit, unit, float(value), "without_solve")
    for i, row in enumerate(stiffness):
        for j, value in enumerate(row):
            yield curved.stiffness(i, j, float(value))


def compare(key, job, arc, result):
    import numpy as np

    actual = matrices(result)
    expected = arc.tip_flexibility(), arc.stiffness()
    address = dict(reference="annular_bend_elasticity/thin", request=identity(job), case=key, solved=True, states={})
    report = compare_expected(dict(**address, values=list(quantities(*expected))),
                              dict(**address, values=list(quantities(*actual))))
    require(report.passed and len(report.measurements) == 180, "thin element differs " + key)
    relative = [float(np.max(abs(a - b)) / np.max(abs(b))) for a, b in zip(actual, expected)]
    return actual[0], relative


def check():
    source = generator()
    figures = reference("annular_bend_elasticity", "figures.json")
    compliance = reference("annular_bend_elasticity", "compliance.json")
    trials = list(grid(source, figures, compliance))
    jobs = {name: job for name, job, *_ in trials}
    require(len(trials) == len(jobs) == 253, "wrong isolated bend population")
    outputs = [curved.read_outputs(jobs, tool, live.work / f"annular-{i}") for i, tool in enumerate(live.builds)]
    require(live.agreed(outputs), "changed bend formation, axes or matrices")
    bound = figures["limits"]["frame_solver.quarter_circle_closed_form"]["bound"]
    require(source.quarter_closed_form(trials[-1][2].sec) <= bound, "quarter-circle closed form")
    maximum = [0., 0.]
    formed = refused = quarters = radial = 0
    for key, job, arc, matrix, degrees, treatment in trials:
        response = outputs[0][key]
        if degrees == 180:
            require(response == {"Err": f"RadiusCannotSpanChord {{ radius: {arc.R}, chord_length: {2 * arc.R} }}"},
                    "wrong overlong chord refusal " + key)
            refused += 1
            continue
        flex, errors = compare(key, job, arc, response["Ok"])
        maximum = list(map(max, maximum, errors))
        if treatment == "quarter":
            require(errors[0] <= bound, "quarter-circle flexibility " + key)
            quarters += 1
            continue
        formed += 1
        if degrees == 90 and treatment == "fit":
            elastic = source.arc_for(arc.R, math.radians(degrees), arc.sec, compliance=matrix)
            direction = arc.frame(arc.phi)[1]
            reference_value = direction @ elastic.tip_flexibility()[:3, :3] @ direction
            effect = 100 * (direction @ flex[:3, :3] @ direction / reference_value - 1)
            expected = figures["figures"]["bend_alone.fit.radial_90." + key.split("/")[0]][0]
            require(abs(effect - expected) <= max(source.ATOL, source.RTOL * abs(expected)),
                    "radial figure differs " + key)
            radial += 1
    require((formed, refused, quarters, radial) == (200, 50, 3, 25), "incomplete isolated bend trials")
    return dict(formed=formed, overlong=refused, quarters=quarters, radial=radial,
                maximum_relative=maximum, requests=identity(jobs), responses=identity(outputs[0]))
