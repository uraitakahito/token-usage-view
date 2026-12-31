// 「概要」（/）とセッションの画面（/?session=<id>）が、偽の castlist（e2e/stub.mjs）から読んで、本物のブラウザで起きる。
// 画面は canvas 1 枚なので、見るのは `data-` の欄と、画面が読んだ API の答え。
import { expect, test } from '@playwright/test';
import { body, collectProblems, openReady } from './helpers';

const API = '/api/usage';
const SESSION = '019a0000-0000-7000-8000-000000000001';

/** 画面が `asked`（path と引数）を読んだ答え。 */
const answerOf = (page: import('@playwright/test').Page, asked: string) =>
  page.waitForResponse((r) => {
    const at = new URL(r.url());
    return at.pathname + at.search === asked;
  });

for (const { url, asked, view, period } of [
  { url: '/', asked: API, view: 'dashboard', period: '24h' },
  { url: '/?period=7d&project=ai', asked: `${API}?period=7d&project=ai`, view: 'dashboard', period: '7d' },
  { url: `/?session=${SESSION}`, asked: `${API}?session=${SESSION}`, view: 'session', period: '30d' },
]) {
  test(`${url} を開くと、${asked} を読んで「概要」が起きる（console の誤りと CSP の違反は 0）`, async ({ page }) => {
    const problems = collectProblems(page);
    const answer = answerOf(page, asked);
    await openReady(page, url);
    const json = await (await answer).json();
    expect(json.period).toBe(period);
    expect(json.tally.total.cost).toBeGreaterThan(0);
    expect(json.tally.spans.length).toBeGreaterThan(0);
    if (view === 'session') {
      expect(json.session).toMatchObject({ state: 'ready', data: { id: SESSION, name: 'ai-118-swe.1' } });
      expect(json.previous).toBeNull();
      expect(json.tally.sessions.map((s: any) => s.id)).toEqual([SESSION]);
      // 文脈の伸びの図: 窓はラベルの 200,000、要約は期間の内の物、時ごとの最大は行から。
      expect(json.session.data.window).toEqual({ tokens: 200000, set: true });
      expect(json.session.data.compactions.length).toBeGreaterThan(0);
      expect(json.context.peaks.length).toBeGreaterThan(0);
      // プロジェクトは folder の終わりの名、課題は tpm.key から（tpm.subject の無い開発者のセッション）。
      expect(json.session.data).toMatchObject({ project: 'ai', role: 'software-engineer', subject: 'AI-118' });
    } else {
      expect(json.previous.state).toBe('ready');
      expect(json.context).toBeNull();
      // プロジェクトの札は folder の終わりの名（引数も、この名で受ける）。path は答えの `path` に。
      const names = json.tally.projects.map((p: any) => p.name);
      expect(names).toEqual(expect.arrayContaining(['ai', 'four-keys']));
      expect(names.every((name: string) => !name.includes('/'))).toBe(true);
      expect(json.tally.projects.find((p: any) => p.name === 'ai').path).toBe('/work/projects/ai');
      // 課題は tpm.subject → tpm.key の親 → 名の順。課題をまたぐ役割（tpm・director・devops・auditor）は課題を持たない。
      const subject = (name: string) => json.tally.sessions.find((s: any) => s.name === name)?.subject ?? null;
      if (url === '/') {
        expect(subject('capture-475-swe.1')).toBe('CAPTURE-475');
        expect(subject('ai-118-staff.1')).toBe('AI-118');
        expect(subject('tpm.1')).toBeNull();
        expect(subject('director.1')).toBeNull();
        expect(json.tally.subjects.map((g: any) => g.name)).toEqual(expect.arrayContaining(['AI-118', 'CAPTURE-475', 'FK-12', null]));
      } else {
        // project=ai は path /work/projects/ai のプロジェクトに当たる。
        expect(json.tally.sessions.map((s: any) => s.name).sort()).toEqual(['ai-118-staff.1', 'ai-118-swe.1', 'audit.1', 'tpm.1']);
      }
    }
    await expect(body(page)).toHaveAttribute('data-usage', 'ready');
    await expect(body(page)).toHaveAttribute('data-view', view);
    // 描けている（一色のままでない）。
    const picture = await page.screenshot();
    expect(picture.length, '画面の絵の大きさ').toBeGreaterThan(10_000);
    expect(problems).toEqual([]);
  });
}

test('セッションの id が小文字の UUID でなければ、castlist に聞かずに断る', async ({ page }) => {
  const answer = page.waitForResponse((r) => new URL(r.url()).pathname === API);
  await openReady(page, '/?session=ai-118-swe.1');
  const refused = await answer;
  expect(refused.status()).toBe(400);
  expect((await refused.json()).why).toEqual({ key: 'params-session', values: { id: 'ai-118-swe.1' } });
  await expect(body(page)).toHaveAttribute('data-usage', 'failed');
});

test('知らない引数は、server が断り、画面はその訳を出す', async ({ page }) => {
  const answer = page.waitForResponse((r) => new URL(r.url()).pathname === API);
  await openReady(page, '/?week=1');
  const refused = await answer;
  expect(refused.status()).toBe(400);
  expect((await refused.json()).why).toEqual({
    key: 'params-unknown',
    values: { known: { list: ['period', 'from', 'to', 'project', 'session'] }, name: 'week' },
  });
  await expect(body(page)).toHaveAttribute('data-usage', 'failed');
});
