#!/usr/bin/env python3
"""The examples as FMUs, for a release (build.yml):

  example-fmus.py export FABELICA OUT [--cc CC]   each example as an FMU of FMI 2 and 3, with this
                                                  computer's binary, into OUT/fmi2 and OUT/fmi3
  example-fmus.py merge OUT IN...                 one FMU per example with the binaries of every IN
                                                  (exports of one commit on other platforms), and
                                                  OUT/fabelica-example-fmus-fmi2.zip, -fmi3.zip
  example-fmus.py check DIR                       each FMU in DIR/fmi2, DIR/fmi3 run by FMPy for a while

An export is reproducible (the same diagram, the same FMU), so the exports of one commit on
several platforms differ in their binaries alone: an example whose exports differ otherwise (a
constant a platform's libm folds a bit apart) merge leaves out of the archive, and its README says so. A diagram the
export refuses (a SPICE or MCU block, what rumoca's C does not run yet) is listed in refused.txt.
"""
import os, re, subprocess, sys, zipfile

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
EXAMPLES = os.path.join(ROOT, 'examples')


def export(fabelica, out, cc=None):
    refused = []
    for fmi in ('fmi2', 'fmi3'):
        os.makedirs(os.path.join(out, fmi), exist_ok=True)
    # (a package beside the examples, B1Station's parts, is none of them)
    is_package = lambda f: re.match(r'\s*(within[^;]*;\s*)?package\b', open(os.path.join(EXAMPLES, f), encoding='utf-8').read())
    for name in sorted(f[:-3] for f in os.listdir(EXAMPLES) if f.endswith('.mo') and not is_package(f)):
        for fmi in ('2', '3'):
            into = os.path.join(out, 'fmi' + fmi)
            cmd = [fabelica, '--mo-export', os.path.join(EXAMPLES, name + '.mo'), '--to', 'fmu', '--fmi', fmi, '--into', into]
            # (fabelica writes UTF-8; Windows' locale would read it as cp1252)
            r = subprocess.run(cmd + (['--cc', cc] if cc else []), capture_output=True, encoding='utf-8', errors='replace')
            said = (r.stdout + r.stderr).strip()
            if 'sources only' in said:
                sys.exit(f'{name} (FMI {fmi}) has no binary: {said}')
            if r.returncode != 0:
                refused.append(f'{name} (FMI {fmi}): {said.splitlines()[-1] if said else "refused"}')
    with open(os.path.join(out, 'refused.txt'), 'w', encoding='utf-8') as f:
        f.write('\n'.join(refused) + '\n')
    print(f'exported into {out}; {len(refused)} refused (refused.txt)')


def merge(out, ins):
    for fmi in ('fmi2', 'fmi3'):
        os.makedirs(os.path.join(out, fmi), exist_ok=True)
        for d in ins:
            if not os.path.isdir(os.path.join(d, fmi)):
                sys.exit(f'{d} has no {fmi} folder: its export did not run')
        names = sorted({f for d in ins for f in os.listdir(os.path.join(d, fmi)) if f.endswith('.fmu')})
        merged, apart = [], []
        for name in names:
            entries, why = {}, None
            for d in ins:
                path = os.path.join(d, fmi, name)
                if not os.path.exists(path):
                    why = f'missing from {d}'
                    break
                with zipfile.ZipFile(path) as z:
                    for n in z.namelist():
                        data = z.read(n)
                        if n in entries and entries[n] != data and not n.startswith('binaries/'):
                            why = f'{n} differs between the platforms\' exports'
                        entries.setdefault(n, data)
            # (an example whose exports differ beyond their binaries, a constant folded a bit apart by a
            # platform's libm, has no FMU for all three: left out of the archive and said, not the archive)
            if why:
                apart.append(f'{name[:-4]}: {why}')
                print(f'{fmi}/{name}: left out, {why}')
                continue
            with zipfile.ZipFile(os.path.join(out, fmi, name), 'w', zipfile.ZIP_DEFLATED) as z:
                for n in sorted(entries):
                    z.writestr(n, entries[n])
            merged.append(name)
            platforms = sorted({n.split('/')[1] for n in entries if n.startswith('binaries/') and n.count('/') == 2})
            print(f'{fmi}/{name}: {", ".join(platforms)}')
        with zipfile.ZipFile(os.path.join(out, f'fabelica-example-fmus-{fmi}.zip'), 'w', zipfile.ZIP_DEFLATED) as z:
            for name in merged:
                z.write(os.path.join(out, fmi, name), name)
            refused = open(os.path.join(ins[0], 'refused.txt'), encoding='utf-8').read() + ''.join(f'{a} (not on every platform alike)\n' for a in apart)
            z.writestr('README.txt', README.format(version=fmi[-1], count=len(merged), refused=refused))


README = """fabelica's examples as FMUs of FMI {version}.0 ({count} FMUs)

Each FMU holds its C sources and binaries for Windows (x86-64), Linux (x86-64) and macOS
(Apple silicon and Intel), and serves both co-simulation and model exchange. Its parameters
and inputs start as in the example; the example's stop time is not part of it: set it in
the importer. How the FMUs are made: https://fab21-hochschule-dusseldorf.github.io/fabelica/how-to/export-fmu/

Not exported (the export says why):
{refused}"""


def check(directory):
    from fmpy import simulate_fmu
    failed = []
    for fmi in ('fmi2', 'fmi3'):
        for name in sorted(os.listdir(os.path.join(directory, fmi))):
            if not name.endswith('.fmu'):
                continue
            text = open(os.path.join(EXAMPLES, name[:-4] + '.mo')).read()
            stop = re.search(r'StopTime\s*=\s*([0-9.eE+-]+)', text)
            stop = min(float(stop.group(1)) if stop else 1.0, 10.0)
            for interface in ('CoSimulation', 'ModelExchange'):
                try:
                    # FMPy ends a run past its timeout without an error: an end short of the stop is the failure
                    rows = simulate_fmu(os.path.join(directory, fmi, name), fmi_type=interface, stop_time=stop, output_interval=stop / 50, timeout=120)
                    if rows['time'][-1] < stop - 1e-6 * stop:
                        failed.append(f'{fmi}/{name} {interface}: stopped at t = {rows["time"][-1]:.6g} s of {stop:g} s')
                except Exception as e:
                    failed.append(f'{fmi}/{name} {interface}: {str(e)[:200]}')
    print('\n'.join(failed) or 'every FMU ran')
    sys.exit(1 if failed else 0)


if __name__ == '__main__':
    command, args = sys.argv[1], sys.argv[2:]
    if command == 'export':
        cc = args[args.index('--cc') + 1] if '--cc' in args else None
        export(args[0], args[1], cc)
    elif command == 'merge':
        merge(args[0], args[1:])
    elif command == 'check':
        check(args[0])
    else:
        sys.exit(__doc__)
