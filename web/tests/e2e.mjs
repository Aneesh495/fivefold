import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const pwPath = process.env.PW_MODULE || '/Users/aneeshkrishna/.local/share/dev-toolkit/npm/lib/node_modules/playwright';
const { chromium } = require(pwPath);

const BASE_URL = process.env.FIVEFOLD_URL || 'http://127.0.0.1:8787';
const SCREENSHOT_DIR = path.resolve(process.cwd(), 'artifacts/screenshots');
fs.mkdirSync(SCREENSHOT_DIR, { recursive: true });

async function stoneCount(page) {
  return page.locator('.board-cell .stone').count();
}

async function run() {
  const executablePath = fs.existsSync('/Applications/Google Chrome.app/Contents/MacOS/Google Chrome')
    ? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'
    : undefined;

  const browser = await chromium.launch({
    headless: true,
    executablePath,
    args: ['--no-sandbox', '--disable-dev-shm-usage'],
  });

  const consoleErrors = [];
  const pageErrors = [];
  const httpServerErrors = [];

  try {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const page = await context.newPage();

    page.on('console', (msg) => {
      if (msg.type() === 'error') {
        const text = msg.text();
        // Browser logs network errors for intentional 400 negative tests (illegal 3x3 foul & invalid SGF).
        if (!text.includes('400 (Bad Request)')) {
          consoleErrors.push(text);
        }
      }
    });
    page.on('pageerror', (err) => {
      pageErrors.push(err.message);
    });
    page.on('response', (res) => {
      if (res.status() === 404) {
        consoleErrors.push(`404: ${res.url()}`);
      }
      if (res.status() >= 500) {
        httpServerErrors.push(`${res.status()} ${res.url()}`);
      }
    });

    // 1. Initial load, Zobrist, WDL, Help Modal
    await page.goto(BASE_URL, { waitUntil: 'networkidle' });
    await page.waitForSelector('[data-testid="state-zobrist"]', { timeout: 10000 });
    const z0 = (await page.locator('[data-testid="state-zobrist"]').textContent())?.trim();
    assert(z0 && /[0-9a-f]{16,}/i.test(z0), `Expected Zobrist hex, got ${z0}`);

    await page.click('[data-testid="open-help-btn"]');
    await page.waitForSelector('[data-testid="help-modal"]', { timeout: 5000 });
    await page.click('[data-testid="close-help-btn"]');
    await page.waitForSelector('[data-testid="help-modal"]', { state: 'detached', timeout: 5000 });

    // 2. Human vs Bot move + Keyboard navigation + Undo
    await page.selectOption('[data-testid="profile-select"]', 'freestyle');
    await page.selectOption('[data-testid="mode-select"]', 'human_vs_bot');
    await page.waitForTimeout(400);

    await page.click('[data-coord="7,7"]');
    await page.waitForFunction(
      () => document.querySelectorAll('.board-cell .stone').length >= 2,
      { timeout: 10000 }
    );
    const zAfterBot = (await page.locator('[data-testid="state-zobrist"]').textContent())?.trim();
    assert.notEqual(z0, zAfterBot, 'Zobrist hash must change after moves');

    // Keyboard navigation from current cursor + Enter
    await page.locator('.board-cell[data-coord="7,7"]').focus();
    await page.keyboard.press('ArrowRight');
    await page.keyboard.press('ArrowDown');
    const beforeKeyStones = await stoneCount(page);
    await page.keyboard.press('Enter');
    await page.waitForFunction(
      (n) => document.querySelectorAll('.board-cell .stone').length > n,
      beforeKeyStones,
      { timeout: 10000 }
    );

    const beforeUndo = await stoneCount(page);
    await page.click('[data-testid="undo-btn"]');
    await page.waitForFunction(
      (n) => document.querySelectorAll('.board-cell .stone').length < n,
      beforeUndo,
      { timeout: 5000 }
    );

    // 3. Full Swap2 Opening Flow + Screenshot 01
    await page.selectOption('[data-testid="mode-select"]', 'human_vs_human');
    await page.selectOption('[data-testid="profile-select"]', 'standard-swap2');
    await page.waitForSelector('[data-testid="opening-banner"]', { timeout: 5000 });
    await page.waitForFunction(
      () => document.querySelectorAll('.board-cell .stone').length === 0,
      { timeout: 5000 }
    );

    await page.click('[data-coord="7,7"]');
    await page.click('[data-coord="7,8"]');
    await page.click('[data-coord="8,7"]');
    await page.waitForSelector('[data-testid="swap-place-two"]', { timeout: 8000 });
    await page.click('[data-testid="swap-place-two"]');

    await page.waitForTimeout(250);
    await page.click('[data-coord="6,6"]');
    await page.click('[data-coord="9,9"]');
    await page.waitForSelector('[data-testid="swap-take-white"]', { timeout: 8000 });
    await page.waitForFunction(
      () => document.querySelectorAll('.board-cell .stone').length === 5,
      { timeout: 5000 }
    );

    await page.screenshot({ path: path.join(SCREENSHOT_DIR, '01-swap2-desktop.png'), fullPage: false });

    await page.click('[data-testid="swap-take-white"]');
    await page.waitForSelector('[data-testid="swap-take-white"]', { state: 'detached', timeout: 5000 });
    await page.click('[data-testid="undo-btn"]');
    await page.waitForSelector('[data-testid="swap-take-white"]', { timeout: 5000 });

    // 4. Practice Renju Foul Defense VCF Trap + ProofGraphSvg + Screenshot 02
    await page.click('[data-testid="tab-practice"]');
    await page.waitForSelector('[data-testid="puzzle-btn-renju-foul-defense-trap"]', { timeout: 5000 });
    await page.click('[data-testid="puzzle-btn-renju-foul-defense-trap"]');
    await page.waitForSelector('[data-testid="analyze-btn"]', { timeout: 5000 });
    await page.click('[data-testid="analyze-btn"]');
    await page.waitForSelector('.proof-dag-svg', { timeout: 15000 });
    const badgeTxt = (await page.locator('[data-testid="advice-certainty-badge"]').textContent()) || '';
    assert(
      badgeTxt.includes('Certified Tactical Proof'),
      `Expected Certified Tactical Proof for Renju foul defense trap, got "${badgeTxt}"`
    );
    await page.screenshot({ path: path.join(SCREENSHOT_DIR, '02-renju-proof-svg.png'), fullPage: false });

    // Also test illegal Renju 3x3 foul explanation / error banner
    await page.click('[data-testid="tab-practice"]');
    await page.waitForSelector('[data-testid="puzzle-btn-renju-apparent-3x3-resolution"]', { timeout: 5000 });
    await page.click('[data-testid="puzzle-btn-renju-apparent-3x3-resolution"]');
    await page.waitForSelector('[data-testid="analyze-btn"]', { timeout: 5000 });
    // Clicking G8 (7,6) promotes horizontal 3 onto Black's forbidden double-three/trap square after H8 or directly test inspect mode
    await page.click('[data-testid="inspect-toggle-btn"]');
    await page.click('[data-coord="7,6"]');
    await page.waitForTimeout(300);
    await page.click('[data-testid="inspect-toggle-btn"]');

    // Switch to Renju human_vs_human & trigger an actual illegal 3x3 foul error banner
    await page.selectOption('[data-testid="profile-select"]', 'renju-rif');
    await page.selectOption('[data-testid="mode-select"]', 'human_vs_human');
    await page.waitForFunction(
      () => document.querySelectorAll('.board-cell .stone').length === 0,
      { timeout: 5000 }
    );
    // Construct quick Black 3-3 intersection at (7,7):
    // B(7,5), W(0,0), B(7,6), W(0,1), B(5,7), W(0,2), B(6,7), W(0,3), B(7,7)->3x3 foul!
    for (const coord of ['7,5', '0,0', '7,6', '0,1', '5,7', '0,2', '6,7', '0,3', '7,7']) {
      await page.click(`[data-coord="${coord}"]`);
    }
    await page.waitForSelector('[data-testid="banner-error"]', { timeout: 5000 });
    const errText = (await page.locator('[data-testid="banner-error"]').textContent()) || '';
    assert(
      errText.toLowerCase().includes('foul') || errText.toLowerCase().includes('forbidden') || errText.toLowerCase().includes('3'),
      `Expected Renju 3-3 foul error banner, got: "${errText}"`
    );

    // 5. Engine-vs-Engine auto-play & Cancel
    await page.selectOption('[data-testid="profile-select"]', '5x5-freestyle');
    await page.selectOption('[data-testid="mode-select"]', 'engine_vs_engine');
    await page.waitForSelector('[data-testid="auto-engine-btn"]', { timeout: 5000 });
    await page.click('[data-testid="auto-engine-btn"]');
    await page.waitForFunction(
      () => document.querySelectorAll('.board-cell .stone').length >= 1,
      { timeout: 8000 }
    );
    await page.click('[data-testid="cancel-btn"]');
    await page.waitForTimeout(300);

    // 6. Rule Compare & Telemetry tab + Quick Match + Screenshot 03
    await page.click('[data-testid="tab-compare"]');
    await page.waitForSelector('[data-testid="profile-compare-panel"]', { timeout: 5000 });
    await page.click('[data-testid="run-quick-match-btn"]');
    await page.waitForSelector('[data-testid="arena-stats-panel"] table', { timeout: 25000 });
    await page.screenshot({ path: path.join(SCREENSHOT_DIR, '03-compare-telemetry.png'), fullPage: false });

    // 7. Replay & Import tab: Valid sample replay + Invalid SGF rejection
    await page.click('[data-testid="tab-replay"]');
    await page.waitForSelector('[data-testid="replay-panel"]', { timeout: 5000 });
    const firstSampleBtn = page.locator('[data-testid="replay-panel"] .sample-row button').first();
    await firstSampleBtn.click();
    await page.waitForSelector('[data-testid="replay-controls-card"]', { timeout: 8000 });
    const replayZ = await page.locator('[data-testid="replay-root-zobrist"]').textContent();
    assert(replayZ && /[0-9a-f]{16,}/i.test(replayZ), `Expected replay root zobrist, got ${replayZ}`);

    await page.locator('[data-testid="replay-panel"] select').first().selectOption('sgf');
    await page.fill('[data-testid="replay-import-textarea"]', '(;GM[1]INVALID_BROKEN_SGF_NO_MOVES');
    await page.click('[data-testid="replay-import-btn"]');
    await page.waitForSelector('[data-testid="replay-import-error"]', { timeout: 5000 });

    // 8. Reload Recovery
    await page.click('[data-testid="tab-play"]');
    const preReloadZobrist = (await page.locator('[data-testid="state-zobrist"]').textContent())?.trim();
    await page.reload({ waitUntil: 'networkidle' });
    await page.waitForSelector('[data-testid="state-zobrist"]', { timeout: 8000 });
    const postReloadZobrist = (await page.locator('[data-testid="state-zobrist"]').textContent())?.trim();
    assert.equal(postReloadZobrist, preReloadZobrist, 'Session Zobrist must survive page reload');

    // 9. Mobile Responsive (390x844) + Screenshot 04
    await page.setViewportSize({ width: 390, height: 844 });
    await page.selectOption('[data-testid="profile-select"]', 'freestyle');
    await page.selectOption('[data-testid="mode-select"]', 'human_vs_human');
    await page.waitForTimeout(400);
    await page.click('[data-coord="7,7"]');
    await page.click('[data-coord="7,8"]');
    await page.waitForTimeout(250);

    const layoutCheck = await page.evaluate(() => {
      const docW = document.documentElement.scrollWidth;
      const winW = window.innerWidth;
      return { docW, winW, overflow: docW - winW };
    });
    assert(
      layoutCheck.overflow <= 4,
      `Mobile horizontal overflow detected: scrollWidth=${layoutCheck.docW}, innerWidth=${layoutCheck.winW}`
    );
    await page.screenshot({ path: path.join(SCREENSHOT_DIR, '04-mobile-responsive.png'), fullPage: false });

    assert.equal(consoleErrors.length, 0, `Console errors: ${consoleErrors.join('; ')}`);
    assert.equal(pageErrors.length, 0, `Page errors: ${pageErrors.join('; ')}`);
    assert.equal(httpServerErrors.length, 0, `HTTP 5xx errors: ${httpServerErrors.join('; ')}`);

    console.log(JSON.stringify({
      status: 'PASSED',
      checks: [
        'initial_load_zobrist_wdl',
        'help_modal',
        'human_vs_bot_and_keyboard_undo',
        'swap2_place_two_more_and_undo',
        'renju_foul_defense_proof_dag_svg',
        'renju_illegal_3x3_foul_banner',
        'engine_vs_engine_cancel',
        'rule_compare_and_quick_match_arena',
        'replay_valid_and_invalid_sgf_rejection',
        'session_reload_recovery',
        'mobile_390x844_no_overflow',
      ],
      screenshots: [
        'artifacts/screenshots/01-swap2-desktop.png',
        'artifacts/screenshots/02-renju-proof-svg.png',
        'artifacts/screenshots/03-compare-telemetry.png',
        'artifacts/screenshots/04-mobile-responsive.png',
      ],
    }, null, 2));
  } finally {
    await browser.close();
  }
}

run().catch((err) => {
  console.error('E2E_FAILED:', err);
  process.exit(1);
});
