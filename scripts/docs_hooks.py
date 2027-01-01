"""MkDocs hooks: the examples' Modelica files and the tutorials' videos are served with the site.

The examples' pages (docs/examples/) link each example's file to download, `TankWithPlc.mo`: the one in
examples/ (outside docs/, where the app takes it from), served as examples/TankWithPlc.mo; an APC file
there (`ApcTank.apc`), a measured test (`LevelFlowRig-flow-steps.csv`) and a look (`InvertedPendulum.scad`) too.
An example of a package and a folder of its own files besides (ZIPS: B1Station, its package B1 and its
Resources/; LabRigFilling and its FMU block's LabRig.fmu; PicoLedDimmerC and its C firmware's folder) as one archive, examples/<name>.zip.

scripts/docs-video.py makes the videos in build/videos/ (not in git: 20 MB, and made again whenever a
tutorial changes). A page shows one with `<video>` from `../videos/<name>.mp4`; after the build this
copies build/videos/<name>.mp4 into the site, and its subtitles (.srt) as WebVTT for the player.

`mkdocs gh-deploy` refuses to publish a page whose video is missing (an empty player); a plain
build or `mkdocs serve` only says so, so the pages can be checked without the videos (CI).
"""
import io
import pathlib
import re
import shutil
import zipfile

from mkdocs.exceptions import PluginError
from mkdocs.structure.files import File

# (an example with files of its own beside it: what goes into its archive, examples/<name>.zip)
ZIPS = {"B1Station": ("B1Station.mo", "B1.mo", "Resources"), "LabRigFilling": ("LabRigFilling.mo", "LabRig.fmu"), "PicoBusSensors": ("PicoBusSensors.mo", "BusPico.mcu.json", "bus"), "PicoPendulumDisplay": ("PicoPendulumDisplay.mo", "PendulumPico.mcu.json", "pendulum"), "PicoGreenhouse": ("PicoGreenhouse.mo", "GreenhousePico.mcu.json", "greenhouse"), "PicoLedDimmerC": ("PicoLedDimmerC.mo", "DimmerCPico.mcu.json", "dimmer_c")}
SHOWN = re.compile(r'src="(?:\.\./)*videos/([\w-]+)\.mp4"')
state = {"command": "build", "wanted": set()}


def on_startup(command, **_):
    state["command"] = command


def on_files(files, config, **_):
    ex = pathlib.Path(config.config_file_path).parent / "examples"
    for mo in sorted([*ex.glob("*.mo"), *ex.glob("*.apc"), *ex.glob("*.csv"), *ex.glob("*.asc"), *ex.glob("*.scad"), *ex.glob("*.stl"), *ex.glob("*.mcu.json")]):
        files.append(File.generated(config, f"examples/{mo.name}", abs_src_path=str(mo)))
    # (an MCU block's program, in a folder of its own: dimmer/main.py)
    for py in sorted(ex.glob("*/main.py")):
        files.append(File.generated(config, f"examples/{py.parent.name}/{py.name}", abs_src_path=str(py)))
    for name, parts in ZIPS.items():
        buf = io.BytesIO()
        with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
            for part in parts:
                for f in sorted([ex / part] if (ex / part).is_file() else (ex / part).rglob("*")):
                    # (not a C firmware's ELF its build leaves beside its sources: its paths are the builder's)
                    if f.is_file() and f.suffix != ".elf":
                        z.write(f, f"{name}/{f.relative_to(ex)}")
        files.append(File.generated(config, f"examples/{name}.zip", content=buf.getvalue()))
    return files


def on_pre_build(config, **_):
    state["wanted"] = set()


def on_page_content(html, page, **_):
    state["wanted"].update(SHOWN.findall(html))
    return html


def on_post_build(config, **_):
    made = pathlib.Path(config.config_file_path).parent / "build" / "videos"
    out = pathlib.Path(config.site_dir) / "videos"
    missing = sorted(n for n in state["wanted"] if not (made / f"{n}.mp4").exists())
    if missing:
        why = f"videos missing in {made}: {', '.join(missing)} (scripts/docs-video.py makes them)"
        if state["command"] == "gh-deploy":
            raise PluginError(why)
        print(f"WARNING - {why}")
    out.mkdir(parents=True, exist_ok=True)
    for name in sorted(state["wanted"] - set(missing)):
        shutil.copy2(made / f"{name}.mp4", out / f"{name}.mp4")
        srt = made / f"{name}.srt"
        if srt.exists():
            vtt = re.sub(r"(\d\d:\d\d:\d\d),(\d\d\d)", r"\1.\2", srt.read_text(encoding="utf-8"))
            (out / f"{name}.vtt").write_text("WEBVTT\n\n" + vtt, encoding="utf-8")
