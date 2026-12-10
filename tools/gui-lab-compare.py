"""Compare kargui and the existing Tauri GUI Lab on Windows."""

import argparse
from contextlib import contextmanager
import hashlib
import importlib
import json
from pathlib import Path
import platform
import random
import subprocess
import sys
from time import sleep


ROWS = (1_000, 50_000)
CLIENT = (560, 360)  # logical pixels
SETTLE = 0.75
SEED = 42
MAX_ATTEMPTS = 3
BACKEND = 'dxgi'
TRIAL_ERRORS = (OSError, RuntimeError, ValueError, subprocess.SubprocessError)


def read_reference(root):
    sys.dont_write_bytecode = True
    sys.path.insert(0, str(root / 'bench'))
    try:
        return importlib.import_module('rust_gui_visual')  # imports measure from the same directory
    finally:
        sys.path.pop(0)


def windows_settings(visual):
    m = visual.m
    context = m.c.c_void_p(-4)  # DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2
    set_context = m.bind(m.U, 'SetProcessDpiAwarenessContext', m.w.BOOL, m.c.c_void_p)
    if not set_context(context):
        error = m.c.get_last_error()
        get_context = m.bind(m.U, 'GetThreadDpiAwarenessContext', m.c.c_void_p)
        equal = m.bind(m.U, 'AreDpiAwarenessContextsEqual', m.w.BOOL, m.c.c_void_p, m.c.c_void_p)
        if not equal(get_context(), context):
            raise m.c.WinError(error)
    lines = m.w.UINT()
    if not visual.system_parameters(0x68, 0, m.c.byref(lines), 0):  # SPI_GETWHEELSCROLLLINES
        raise m.c.WinError(m.c.get_last_error())
    if not 0 < lines.value <= 8:
        raise RuntimeError('The current Windows wheel setting would prevent comparable movement.')
    return lines.value


@contextmanager
def restore_cursor(m):
    # Also restore if a reference helper fails during process cleanup.
    cursor = m.w.POINT()
    if not m.get_cursor(m.c.byref(cursor)):
        raise m.c.WinError(m.c.get_last_error())
    try:
        yield
    finally:
        m.set_cursor(cursor.x, cursor.y)


def client_geometry(m, hwnd):
    client = m.w.RECT()
    if not m.get_client(hwnd, m.c.byref(client)):
        raise m.c.WinError(m.c.get_last_error())
    dpi = m.get_dpi(hwnd)
    size = (client.right - client.left, client.bottom - client.top)
    if not dpi or size != tuple(round(side * dpi / 96) for side in CLIENT):
        raise RuntimeError(f'Expected a {CLIENT[0]}x{CLIENT[1]} logical client; got {size} pixels at {dpi} DPI.')
    return {'dpi': dpi, 'client_px': list(size)}


def capture_png(visual, hwnd, path):
    m = visual.m
    m.focus(hwnd)
    # Check the client corners as well as the list region before taking a desktop crop.
    bounds = ((2, 2), (CLIENT[0] - 2, 2), (2, CLIENT[1] - 2), (CLIENT[0] - 2, CLIENT[1] - 2))
    if any(m.ancestor(m.window_at(m.point(hwnd, x, y)), 2) != hwnd for x, y in bounds):
        raise RuntimeError('The benchmark window is covered or clipped; no screenshot taken.')
    temporary = path.with_suffix('.tmp.png')
    try:
        m.capture(hwnd, temporary)
        temporary.replace(path)
    finally:
        temporary.unlink(missing_ok=True)


def screenshots(visual, probe, spec, log, out, app, expected_geometry, reuse_before=False):
    m = visual.m
    with visual.native_window(spec, log) as (hwnd, proc):
        geometry = client_geometry(m, hwnd)
        if expected_geometry is not None and geometry != expected_geometry:
            raise RuntimeError('Client dimensions or DPI changed between configurations.')
        m.action(hwnd, proc, 'load', 50_000)
        m.action(hwnd, proc, 'filter', 500)
        sleep(0.2)
        before = out / 'screenshots' / f'{app}.png'
        if not reuse_before or not before.is_file():
            capture_png(visual, hwnd, before)
        result = {**geometry, 'before': before.relative_to(out).as_posix()}
        try:
            bounds = visual.screen_region(hwnd)
            _, scroll = visual.scroll_once(probe, BACKEND, bounds, hwnd, proc, visual.PROFILES['notch'])
            if not scroll['net_changed'] or scroll['first_ms'] is None:
                raise RuntimeError('Coarse wheel input did not visibly move the list.')
            after = out / 'scroll-screenshots' / f'{app}.png'
            capture_png(visual, hwnd, after)
            result['after_notch'] = after.relative_to(out).as_posix()
        except TRIAL_ERRORS as exc:
            result['after_notch_error'] = error_text(exc)
        return result


def binary_info(path):
    digest = hashlib.sha256()
    with path.open('rb') as file:
        for chunk in iter(lambda: file.read(1024 * 1024), b''):
            digest.update(chunk)
    return {'path': str(path), 'bytes': path.stat().st_size, 'sha256': digest.hexdigest()}


def error_text(exc):
    return f'{type(exc).__name__}: {exc}'


def save_json(path, data):
    temporary = path.with_suffix('.tmp')
    temporary.write_text(json.dumps(data, indent=2) + '\n', encoding='utf-8')
    temporary.replace(path)


def run(visual, probe, specs, out, reps, wheel_lines, binaries, *, wheel_comparison=False):
    m = visual.m
    trials_path, visual_path = out / 'trials.json', out / 'visual.json'
    trials = []
    data = {
        'backend': BACKEND, 'display_hz': None, 'wheel_lines': wheel_lines,
        'profiles': visual.PROFILES, 'runs': [], 'screenshots': [],
        'metadata': {
            'os': platform.platform(), 'reference_root': str(m.ROOT), 'seed': SEED,
            'reps': reps, 'max_attempts': MAX_ATTEMPTS, 'settle_s': SETTLE,
            'rows': list(ROWS), 'filter_query': 'Group 42', 'display_row_limit': 200,
            'client_logical_px': list(CLIENT), 'screenshot_backend': 'Pillow ImageGrab / DWM window bounds',
            'argv': {app: spec['argv'] for app, spec in specs.items()}, 'binaries': binaries,
        },
    }
    if wheel_comparison:
        data['metadata'].update(mode='wheel-comparison', rows=[50_000])
    else:
        save_json(trials_path, trials)
    save_json(visual_path, data)

    rng = random.Random(SEED)
    jobs = []
    for iteration in range(reps):
        block = [('visual', app, profile, iteration) for app in specs for profile in visual.PROFILES]
        if not wheel_comparison:
            block[:0] = [('trials', app, rows, iteration) for app in specs for rows in ROWS]
        rng.shuffle(block)
        jobs.extend(block)
    # Take proof images separately so screenshots, and failures to capture them,
    # do not change the timed workload or invalidate completed trials.
    block = [('screenshots', app, 'notch', 0) for app in specs]
    rng.shuffle(block)
    jobs.extend(block)

    geometry = None
    for attempt in range(1, MAX_ATTEMPTS + 1):
        failed = []
        for job in jobs:
            kind, app, case, iteration = job
            log = out / 'logs' / f'{kind}-{app}-{case}-{iteration}-attempt{attempt}.log'
            row = {'app': app, 'iteration': iteration, 'attempt': attempt,
                   'log': log.relative_to(out).as_posix()}
            if kind == 'trials':
                row['rows'] = case
            else:
                row['profile'] = case
            label = f'{kind} {app} {case} rep {iteration + 1} attempt {attempt}'
            print(f'{label}: ', end='', flush=True)
            try:
                with restore_cursor(m):
                    if kind == 'trials':
                        row.update(m.trial(app, specs[app], case, iteration, SETTLE, None, log))
                    elif kind == 'visual':
                        backend, hz, paint, scroll = visual.trial(
                            probe, BACKEND, specs[app], visual.PROFILES[case], log)
                        if backend != BACKEND or data['display_hz'] not in (None, hz):
                            raise RuntimeError('Capture backend or display refresh changed between trials.')
                        data['display_hz'] = hz
                        row.update(paint=paint, scroll=scroll)
                    else:
                        row.update(screenshots(visual, probe, specs[app], log, out, app, geometry,
                                               reuse_before=wheel_comparison))
                        geometry = {key: row[key] for key in ('dpi', 'client_px')}
                if 'after_notch_error' in row:
                    if wheel_comparison:
                        failed.append(job)
                        print(f"FAIL: post-scroll PNG unavailable: {row['after_notch_error']}", flush=True)
                    else:
                        print(f"OK; post-scroll PNG unavailable: {row['after_notch_error']}", flush=True)
                else:
                    print('OK', flush=True)
            except TRIAL_ERRORS as exc:
                row['error'] = error_text(exc)
                failed.append(job)
                print(f"FAIL: {row['error']}", flush=True)
            if kind == 'trials':
                trials.append(row)
                save_json(trials_path, trials)
            else:
                data['runs' if kind == 'visual' else 'screenshots'].append(row)
                save_json(visual_path, data)
        jobs = failed
        if not jobs:
            break

    data['missing'] = [{'kind': kind, 'app': app, 'case': case, 'iteration': iteration}
                       for kind, app, case, iteration in jobs]
    save_json(visual_path, data)
    for kind, app, case, iteration in jobs:
        print(f'WARNING: missing {kind} {app} {case}, rep {iteration + 1}', file=sys.stderr)
    return int(bool(jobs))


def main():
    parser = argparse.ArgumentParser(
        description=__doc__,
        epilog='Requires Pillow and an unlocked Windows desktop. Leave the mouse and keyboard alone while it runs.')
    parser.add_argument('--reference-root', type=Path, required=True, help='existing lightCode checkout')
    parser.add_argument('--kargui-exe', type=Path, required=True, help='GUI Lab executable supporting --style')
    parser.add_argument('--out', type=Path, required=True, help='output directory without prior comparison artifacts')
    parser.add_argument('--reps', type=int, default=5, help='repetitions per benchmark configuration (default: 5)')
    parser.add_argument('--wheel-comparison', action='store_true',
                        help='compare immediate/overlay, smooth/overlay and smooth/track in the same '
                             'kargui Tauri-style binary against native Tauri; run only 50k visual trials')
    args = parser.parse_args()
    if args.reps < 1:
        parser.error('--reps must be at least 1')
    if sys.platform != 'win32':
        parser.error('this runner requires Windows')
    root, exe, out = (path.resolve() for path in (args.reference_root, args.kargui_exe, args.out))
    work = root / '.bench' / 'rust-gui'
    catalog, probe = work / 'catalog.json', work / 'visual_probe.exe'
    for path in (root / 'bench' / 'measure.py', root / 'bench' / 'rust_gui_visual.py', catalog, probe, exe):
        if not path.is_file():
            parser.error(f'required file does not exist: {path}')
    if out.is_relative_to(root):
        parser.error('--out must be outside --reference-root')
    directories = ('logs', 'screenshots', 'scroll-screenshots')
    for name in (*directories, 'trials.json', 'visual.json', 'trials.tmp', 'visual.tmp'):
        path = out / name
        if path.exists() or path.is_symlink():
            parser.error(f'output already exists: {path}; use a fresh --out')
    try:
        tauri_spec = json.loads(catalog.read_text(encoding='utf-8'))['tauri']
        tauri = (root / tauri_spec['argv'][0]).resolve(strict=True)
        if not tauri.is_file():
            raise ValueError(f'Tauri executable is not a file: {tauri}')
        tauri_spec['argv'][0] = str(tauri)
        visual = read_reference(root)
        wheel_lines = windows_settings(visual)
        importlib.import_module('PIL.ImageGrab')
        binaries = {'kargui': binary_info(exe), 'tauri': binary_info(tauri), 'visual_probe': binary_info(probe)}
    except (ImportError, KeyError, IndexError, TypeError, *TRIAL_ERRORS) as exc:
        parser.error(error_text(exc))
    if args.wheel_comparison:
        specs = {
            f'kargui-{name}': {'argv': [str(exe), '--style', 'tauri', '--wheel', wheel,
                                      '--scrollbar', scrollbar]}
            for name, wheel, scrollbar in (('before', 'immediate', 'overlay'),
                                           ('smooth', 'smooth', 'overlay'),
                                           ('track', 'smooth', 'track'))
        }
    else:
        specs = {f'kargui-{style}': {'argv': [str(exe), '--style', style]} for style in ('default', 'tauri')}
    specs['tauri'] = tauri_spec
    for name in directories:
        (out / name).mkdir(parents=True)
    return run(visual, probe, specs, out, args.reps, wheel_lines, binaries,
               wheel_comparison=args.wheel_comparison)


if __name__ == '__main__':
    sys.exit(main())
