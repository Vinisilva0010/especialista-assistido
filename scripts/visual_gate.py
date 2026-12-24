"""Drives the real interface in a browser and saves desktop and mobile screenshots.

Run: uv run --with playwright==1.55.0 python scripts/visual_gate.py
Uses a throwaway copy of the synthetic fixtures, so .data is not touched.
Set CHROMIUM to a browser binary if Playwright's own build is not installed.
"""
import os
import pathlib
import shutil
import subprocess
import tempfile
import time
import urllib.request

from playwright.sync_api import expect, sync_playwright

ROOT = pathlib.Path(__file__).resolve().parent.parent
SHOTS = ROOT / 'screenshots'
PORT = 8799
URL = f'http://127.0.0.1:{PORT}/'
SIZES = {'desktop': {'width': 1440, 'height': 900}, 'mobile': {'width': 390, 'height': 844}}


def start(workdir):
    shutil.copytree(ROOT / 'fixtures', workdir / 'fixtures')
    server = subprocess.Popen([ROOT / 'target/release/assisted-specialist'], cwd=workdir,
                              env={**os.environ, 'PORT': str(PORT)})
    for _ in range(50):
        try:
            urllib.request.urlopen(URL, timeout=1)
            return server
        except OSError:
            time.sleep(0.1)
    server.kill()
    raise SystemExit('Server did not start. Run: ./scripts/dev.sh')


def no_sideways_scroll(page):
    wide = page.evaluate('document.documentElement.scrollWidth - window.innerWidth')
    assert wide <= 0, f'page is {wide}px wider than the screen'


def run(page, size, errors):
    shot = lambda name, **kw: page.screenshot(path=SHOTS / f'{size}-{name}.png', **kw)
    page.on('console', lambda m: m.type == 'error' and errors.append(m.text))
    page.on('pageerror', lambda e: errors.append(str(e)))
    page.goto(URL)
    balloon = page.locator('#balloon')
    expect(balloon).to_be_visible()
    shot('1-guide-open')
    for _ in range(5):
        expect(balloon).to_be_in_viewport()
        page.locator('#balloon-next').click()
    expect(balloon).to_be_hidden()
    assert page.evaluate('window.scrollY') == 0
    shot('2-first-screen')
    no_sideways_scroll(page)

    page.locator('.ticket', has_text='T-102').click()
    expect(page.locator('.field.uncertain').first).to_be_visible()
    expect(page.locator('.line.cited').first).to_be_visible()
    shot('3-uncertain')
    shot('3-uncertain-full', full_page=True)
    no_sideways_scroll(page)

    page.locator('.field[data-key=total] .source').first.click()
    expect(page.locator('.line.lead')).to_be_in_viewport()

    page.locator('.ticket', has_text='T-105').click()
    expect(page.locator('.alert')).to_contain_text('It was ignored')
    shot('4-hostile-input')

    page.locator('.ticket', has_text='T-103').click()
    performed = page.locator('.field[data-key=quantity_performed]')
    performed.get_by_role('button', name='Approve').click()
    performed.get_by_label('Why approve').fill('Unsigned session left out of the claim')
    performed.get_by_role('button', name='Save').click()
    expect(performed.locator('.decided')).to_contain_text('Approved')
    for key in ('service_dates', 'total'):
        card = page.locator(f'.field[data-key={key}]')
        card.get_by_role('button', name='Approve').click()
        card.get_by_label('Why approve').fill('Matches the signed sessions')
        card.get_by_role('button', name='Save').click()
        expect(card.locator('.decided')).to_be_visible()
    page.get_by_role('button', name='Approve these').click()
    expect(page.get_by_text('Every field is decided.')).to_be_visible()
    page.get_by_label('Your name').fill('Test Reviewer')
    page.get_by_label('Your role').fill('Technical lead')
    page.locator('#accept').check()
    page.locator('.decision').scroll_into_view_if_needed()
    shot('5-approval-before-stamp')
    page.get_by_role('button', name='Stamp and sign').click()
    expect(page.locator('.stamp')).to_contain_text('Signed')
    page.locator('.stamp').scroll_into_view_if_needed()
    shot('6-approval-signed')
    export = page.request.get(f'{URL}api/tasks/T-103/export').json()
    assert export['sent_to_anyone'] is False and export['signature']['signer'] == 'Test Reviewer'
    no_sideways_scroll(page)


def main():
    SHOTS.mkdir(exist_ok=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=os.environ.get('CHROMIUM') or None)
        for size, viewport in SIZES.items():
            with tempfile.TemporaryDirectory() as tmp:
                server = start(pathlib.Path(tmp))
                errors = []
                try:
                    context = browser.new_context(viewport=viewport)
                    run(context.new_page(), size, errors)
                    context.close()
                finally:
                    server.terminate()
                    server.wait()
                assert not errors, errors
                print(f'{size}: ok')
        browser.close()
    print(f'Screenshots in {SHOTS}')


if __name__ == '__main__':
    main()
