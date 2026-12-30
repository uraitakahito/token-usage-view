// 「負荷との比較」（/observatory）が、偽の castlist と偽の Prometheus（e2e/stub.mjs）から読んで、本物のブラウザで起きる。
// 画面は canvas 1 枚なので、見るのは `data-` の欄と、画面が読んだ API の答え。レポートの帯の link から入り、引数を引き継ぐことも見る。
import { expect, test } from '@playwright/test';
import { body, collectProblems } from './helpers';

const ARGS = 'period=7d&project=ai';

test(`レポートの帯から /observatory?${ARGS} へ移ると、/api/observatory を読んでコスト・トークン・load・セッションを出す（console の誤りと CSP の違反は 0）`, async ({
  page,
}) => {
  const problems = collectProblems(page);
  await page.goto(`/paper?${ARGS}`);
  const answer = page.waitForResponse((r) => {
    const at = new URL(r.url());
    return at.pathname + at.search === `/api/observatory?${ARGS}`;
  });
  await page.locator('a[data-view="observatory"]').click();
  await expect(page).toHaveURL(`/observatory?${ARGS}`);
  await expect(body(page)).toHaveAttribute('data-state', 'ready');
  await expect(body(page)).toHaveAttribute('data-view', 'observatory');
  await expect(body(page)).toHaveAttribute('data-usage', 'ready');
  await expect(body(page)).toHaveAttribute('data-load', 'ready');
  const json = await (await answer).json();
  // 7 日: load は 10 分ごと、コストとトークンは 1 時間ごと。時刻は UTC の秒で、束ねの境はどれも load の点に重なる。
  expect(json.period).toBe('7d');
  expect(json.project).toBe('ai');
  expect([json.step, json.bin]).toEqual([600, 3600]);
  expect(json.window.to - json.window.from).toBe(7 * 86400);
  expect(json.usage.length).toBe(168);
  expect(json.usage.every((b: any) => b.from % json.step === 0)).toBe(true);
  expect(json.usage.reduce((sum: number, b: any) => sum + b.cost, 0)).toBeGreaterThan(0);
  expect(json.sessions.map((s: any) => s.name).sort()).toEqual(['ai-118-staff.1', 'ai-118-swe.1', 'audit.1', 'tpm.1']);
  expect(json.load.state).toBe('ready');
  const points = json.load.data.points;
  expect(points.length).toBeGreaterThan(900);
  expect(points.length).toBeLessThanOrEqual(1009);
  expect(points[0][0]).toBe(json.window.from);
  expect(points.every(([t]: [number, number]) => t % 600 === 0)).toBe(true);
  expect(problems).toEqual([]);
});

test('/api/observatory は session を受けず、/api/usage と同じ 400', async ({ request }) => {
  const response = await request.get('/api/observatory?session=019a0000-0000-7000-8000-000000000001');
  expect(response.status()).toBe(400);
  expect(response.headers()['x-amzn-errortype']).toBe('ValidationException');
  expect((await response.json()).why).toEqual({
    key: 'params-unknown',
    values: { name: 'session', known: { list: ['period', 'from', 'to', 'project'] } },
  });
});
