import { test, expect } from '@playwright/test'
import { currentRelease } from '../../src/data/releases'

test.describe('german landing page', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto('/')
  })

  test('document language is declared as de', async ({ page }) => {
    expect(await page.locator('html').getAttribute('lang')).toBe('de')
  })

  test('hero headline shows the german copy', async ({ page }) => {
    const title = page.locator('h1.hero__title')
    await expect(title).toBeVisible()
    await expect(title).toContainText('Eigene Dokumente')
  })

  test('hero renders exactly three pills', async ({ page }) => {
    await expect(page.locator('.hero__pills .pill')).toHaveCount(3)
  })

  test('header nav offers features, download and github', async ({ page }) => {
    const nav = page.locator('header nav')
    await expect(nav.locator('a[href="#features"]:visible')).toBeVisible()
    await expect(nav.locator('a[href="#download"]:visible')).toBeVisible()
    await expect(nav.locator('a[href="https://github.com/TwoD97/LokLM"]:visible')).toBeVisible()
  })

  test('canonical url is the bare origin', async ({ page }) => {
    expect(await page.locator('link[rel="canonical"]').getAttribute('href')).toBe(
      'https://loklm.com',
    )
  })

  test('alternate links cover de, en and x-default', async ({ page }) => {
    const alternates = await page.locator('link[rel="alternate"]').evaluateAll((nodes) =>
      nodes.map((n) => ({
        hreflang: n.getAttribute('hreflang'),
        href: n.getAttribute('href'),
      })),
    )
    expect(alternates).toContainEqual({ hreflang: 'de', href: 'https://loklm.com' })
    expect(alternates).toContainEqual({ hreflang: 'en', href: 'https://loklm.com/en' })
    expect(alternates).toContainEqual({ hreflang: 'x-default', href: 'https://loklm.com' })
  })

  test('structured data parses as JSON and includes the core types', async ({ page }) => {
    const raw = await page.locator('script[type="application/ld+json"]').allTextContents()
    expect(raw.length).toBeGreaterThanOrEqual(2)
    const types = raw.map((block) => JSON.parse(block)['@type']).sort()
    expect(types).toContain('Organization')
    expect(types).toContain('SoftwareApplication')
  })
})

test.describe('english landing page', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto('/en')
  })

  test('document language is declared as en', async ({ page }) => {
    expect(await page.locator('html').getAttribute('lang')).toBe('en')
  })

  test('hero headline shows the english copy', async ({ page }) => {
    await expect(page.locator('h1.hero__title')).toContainText('Query your own documents')
  })

  test('nav link texts are translated', async ({ page }) => {
    const nav = page.locator('header nav')
    await expect(nav.locator('a[href="#features"]:visible')).toHaveText(/Features/)
    await expect(nav.locator('a[href="#download"]:visible')).toHaveText(/Releases/)
  })

  test('canonical url is /en without a trailing slash (astro trailingSlash config)', async ({
    page,
  }) => {
    expect(await page.locator('link[rel="canonical"]').getAttribute('href')).toBe(
      'https://loklm.com/en',
    )
  })
})

for (const path of ['/', '/en']) {
  test(`${path} separates the native example from the stable release`, async ({ page }) => {
    await page.goto(path)
    await expect(page.locator('[data-download-card]')).toContainText(`v${currentRelease.version}`)
    await expect(page.locator('#download')).toContainText('Electron')
    await expect(page.locator('.hero')).not.toContainText('Electron')
    await expect(page.locator('meta[name="description"]')).toHaveAttribute('content', /native/i)
    await page.locator('.hero__ctas a[href="#how"]').click()
    const language = path === '/' ? 'de' : 'en'
    const tools = page.locator('[data-tools]')
    const tabs = tools.getByRole('tab')
    await expect(tabs).toHaveCount(5)
    await expect(page.locator('.hero figcaption')).toContainText(/Entwicklung|development/)
    for (const [i, name] of [
      'chat', 'citation', 'library', 'quiz', 'writing', 'translation', 'transcription',
    ].entries()) {
      if (i >= 2) await tabs.nth(i - 2).click()
      const src = `/screenshots/${language}/${name}.webp`
      const shot = page.locator(`img[src="${src}"]`)
      await expect(shot).toBeVisible()
      await expect(shot.locator('..')).toHaveAttribute('href', src.replace('.webp', '-full.webp'))
      await shot.scrollIntoViewIfNeeded()
      expect(await shot.evaluate(async (img: HTMLImageElement) => {
        await img.decode()
        return img.naturalWidth >= img.clientWidth &&
          img.naturalWidth === Number(img.getAttribute('width')) &&
          img.naturalHeight === Number(img.getAttribute('height'))
      })).toBe(true)
      await expect(shot).toHaveAttribute('alt', /.+/)
    }
  })

  test(`${path} switches tools by keyboard and restores a shared link`, async ({ page }) => {
    await page.goto(path + '#quiz')
    const tabs = page.locator('[data-tools]').getByRole('tab')
    await expect(page.locator('#quiz')).toBeVisible()
    await tabs.nth(1).focus()
    await page.keyboard.press('ArrowRight')
    await expect(tabs.nth(2)).toBeFocused()
    await expect(page.locator('#writing')).toBeVisible()
    await page.keyboard.press('End')
    await expect(page.locator('#transcription')).toBeVisible()
    await page.keyboard.press('ArrowRight')
    await expect(page.locator('#why')).toBeVisible()
    await expect(page.getByRole('tabpanel')).toHaveCount(1)
    await page.keyboard.press('Tab')
    await expect(page.locator('#why')).toBeFocused()
  })
}

test.describe('without scripts', () => {
  test.use({ javaScriptEnabled: false })
  test('the complete tour is available', async ({ page }) => {
    await page.goto('/en#translation')
    await expect(page.locator('[data-tools] article:visible')).toHaveCount(5)
    await expect(page.locator('#translation')).toBeVisible()
  })
})
