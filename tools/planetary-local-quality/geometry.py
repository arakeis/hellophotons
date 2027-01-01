"""Read exact calculated geometry from either fixed meshes or adaptive points."""


def zones(report):
    if report.get("automatic") is not None:
        return [dict(z) for z in report["zones"] if report["active_nodes"][z["index"]]]
    result = []
    layers = report.get("layers", [{"step": report["settings"]["step"], "radius": report["settings"]["radius"],
             "cols": report["cols"], "rows": report["rows"], "offset": 0}])
    for layer in layers:
        for i in range(layer["cols"]*layer["rows"]):
            index = layer["offset"]+i
            if report["active_nodes"][index]:
                result.append({"index": index, "x": i%layer["cols"]*layer["step"],
                               "y": i//layer["cols"]*layer["step"], "size": 2*layer["radius"]})
    return result


def groups(report):
    if report.get("automatic") is not None:
        points = zones(report)
        return [{"size": size, "spacing": None, "count": sum(z["size"] == size for z in points)} for size in sorted({z["size"] for z in points})]
    layers = report.get("layers", [{"step": report["settings"]["step"], "radius": report["settings"]["radius"],
             "cols": report["cols"], "rows": report["rows"], "offset": 0}])
    return [{"size": 2*l["radius"], "spacing": l["step"],
             "count": sum(report["active_nodes"][l["offset"]:l["offset"]+l["cols"]*l["rows"]])} for l in layers]
