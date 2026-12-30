// レポート（/paper）を、偽の castlist（e2e/stub.mjs）を相手に、本物のブラウザで開く。レポートは server が組む HTML と SVG で、
// script を持たないので、字は DOM に在る（選んで写せる）。印刷の形（@media print）と、上の帯の link が引数を引き継ぐことも見る。
import { expect, test } from '@playwright/test';
import { collectProblems } from './helpers';

const ARGS = 'period=7d&project=ai';

test(`/paper?${ARGS} を開くと、/api/usage と同じコストを字で出し、帯は引数を引き継ぐ（console の誤りと CSP の違反は 0）`, async ({
  page,
  request,
}) => {
  const problems = collectProblems(page);
  const response = await page.goto(`/paper?${ARGS}`);
  expect(response?.status()).toBe(200);
  await expect(page).toHaveTitle('token-usage-view · レポート');
  await expect(page.locator('html')).toHaveAttribute('lang', 'ja');
  expect(await page.locator('script').count(), 'script を置かない').toBe(0);

  // 大きな字のコストは、/api/usage の合計と同じ（同じ答えから描く）。
  const usage = await (await request.get(`/api/usage?${ARGS}`)).json();
  const amount = page.locator('h1.amount');
  await expect(amount).toHaveAttribute('data-micro-usd', String(usage.tally.total.cost));
  await expect(amount).toHaveText(/^\$[0-9,]+\.[0-9]{2}$/);

  // 字は DOM に在り、選んで写せる。
  await amount.selectText();
  expect(await page.evaluate(() => window.getSelection()?.toString())).toBe(await amount.textContent());
  await expect(page.locator('svg.flow text', { hasText: 'software-engineer' })).toHaveCount(1);
  await expect(page.locator('table')).toHaveCount(4);

  // 上の帯: 3 つの見方は、今の引数を引き継ぐ link。
  await expect(page.locator('a[data-view="dashboard"]')).toHaveAttribute('href', `/?${ARGS}`);
  await expect(page.locator('a[data-view="paper"]')).toHaveAttribute('href', `/paper?${ARGS}`);
  await expect(page.locator('a[data-view="observatory"]')).toHaveAttribute('href', `/observatory?${ARGS}`);
  await expect(page.locator('a[data-view="observatory"]')).toHaveText('負荷との比較');

  // 印刷の形: 帯と link の並びを隠す。
  await expect(page.locator('nav.views')).toBeVisible();
  await page.emulateMedia({ media: 'print' });
  await expect(page.locator('nav.views')).toBeHidden();
  await expect(page.locator('nav.filters')).toBeHidden();
  await expect(amount).toBeVisible();
  await page.emulateMedia({ media: 'screen' });

  // 帯の link で、引数のまま「概要」へ戻る。
  await page.locator('a[data-view="dashboard"]').click();
  await expect(page).toHaveURL(`/?${ARGS}`);
  await expect(page.locator('body')).toHaveAttribute('data-state', 'ready');
  expect(problems).toEqual([]);
});

test('知らない引数は、/api/usage と同じ 400 で、訳を HTML で出す', async ({ page }) => {
  const response = await page.goto('/paper?week=1');
  expect(response?.status()).toBe(400);
  await expect(page.locator('h1')).toHaveText('レポートを表示できません');
  await expect(page.locator('p.why')).toHaveText('知らない引数 week（受けるのは period・from・to・project・session）');
});
