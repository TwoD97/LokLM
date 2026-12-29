import { currentRelease, hasInstallers } from '../../src/data/releases'
import { test, expect } from '@playwright/test'

for (const path of ['/', '/en']) {
  test(`${path} shows the published release state`, async ({ page }) => {
    await page.goto(path)
    if (hasInstallers) {
      await expect(page.locator('.hero__ctas .btn-primary')).toHaveAttribute('href', '#download')
      await expect(page.locator('[data-download-card] time')).toHaveAttribute('datetime', currentRelease.releasedAt)
      await expect(page.locator('a[data-platform-link]')).toHaveCount(currentRelease.assets.length)
      const release = 'https://github.com/TwoD97/LokLM/releases'
      const tag = `v${currentRelease.version}`
      await expect(page.locator(`#download a[href="${release}/tag/${tag}"]`)).toBeVisible()
      for (const asset of currentRelease.assets) {
        const row = page.locator(`#download [data-asset-file="${asset.file}"]`)
        await expect(row.locator('a')).toHaveAttribute('href', `${release}/download/${tag}/${asset.file}`)
        await expect(row.locator('[data-checksum]')).toHaveText(asset.sha256)
      }
      return
    }
    const unavailable = path === '/' ? /nicht verfügbar/ : /unavailable/
    await expect(page.locator('.hero__ctas a[href="#download"]')).not.toContainText(/download/i)
    await expect(page.locator('.hero__ctas .btn-primary')).toHaveAttribute('href', '#how')
    await expect(page.locator('[data-download-card] h3').first()).toContainText(/v\d+\.\d+\.\d+/)
    await page.locator('.hero__ctas a[href="#download"]').click()
    await expect(page.locator('#download h2')).toContainText(unavailable)
    await expect(page.locator('#download')).toContainText(/Prüfsumme|checksum/)
    await expect(page.locator('a[data-platform-link]')).toHaveCount(0)
    const schema = await page.locator('script[type="application/ld+json"]').allTextContents()
    expect(schema.join('')).not.toContain('downloadUrl')
    const links = page.locator('[data-download-card] a')
    await expect(links).toHaveCount(2)
    await expect(links.first()).toHaveAttribute('href', 'https://github.com/TwoD97/LokLM/releases/tag/v0.7.4')
    await expect(links.last()).toHaveAttribute('href', /^https:\/\/github\.com\/TwoD97\/LokLM\/blob\/main\/README\.md#quickstart$/)
  })
}

test.describe('verified GitHub installer fixture', () => {
  test.use({ baseURL: 'http://127.0.0.1:4322' })
  test.beforeEach(async ({ page }) => {
    await page.goto('/#download')
  })

  test('the #download section renders', async ({ page }) => {
    await expect(page.locator('#download')).toBeVisible()
    await expect(page.locator('.hero__ctas .btn-primary')).toHaveAttribute('href', '#download')
    await expect(page.locator('.hero__ctas a[href="#download"]')).toContainText(/download/i)
    const schema = await page.locator('script[type="application/ld+json"]').allTextContents()
    expect(schema.join('')).toContain('https://github.com/TwoD97/LokLM/releases/download/v0.7.5/LokLM-x64.exe')
  })

  test('windows card offers a versioned .exe download', async ({ page }) => {
    const link = page.locator('[data-platform-link="windows"]')
    await expect(link).toBeVisible()
    const href = await link.getAttribute('href')
    expect(href).toMatch(/\/v\d+\.\d+\.\d+\/LokLM-x64\.exe$/)
  })

  test('linux card offers a versioned .run installer', async ({ page }) => {
    const link = page.locator('[data-platform-link="linux"][data-asset-variant="run"]')
    await expect(link).toBeVisible()
    const href = await link.getAttribute('href')
    expect(href).toMatch(/LokLM-Setup-.*\.run$/)
    expect(href).toContain('/v')
  })

  test('linux card at least mentions a .deb option', async ({ page }) => {
    // The .deb variant is newer and its button may still be disabled while
    // the release pipeline produces the artefact — so we only check that the
    // card surfaces something recognisably ".deb", not a live link.
    const card = page.locator('[data-platform="linux"]')
    await expect(card).toBeVisible()
    await expect(card).toContainText(/\.deb/)
  })

  for (const path of ['/', '/en']) {
    test(path + ' explains Mac availability without recommending another installer', async ({ page }) => {
      await page.addInitScript(() => {
        Object.defineProperty(navigator, 'userAgentData', { value: { platform: 'Darwin' } })
      })
      await page.goto(path + '?platform=darwin#download')
      await expect(page.locator('[data-mac-notice]')).toContainText(/0\.7\.5.*Mac.*0\.7\.6/)
      await expect(page.locator('[data-platform-link="macos"], a[href$=".dmg"], [data-platform].ring-2')).toHaveCount(0)
    })
  }

  test('each installer exposes its own filename and full checksum', async ({ page }) => {
    const assets = page.locator('#download [data-asset-file]')
    await expect(assets).toHaveCount(3)
    for (const asset of await assets.all()) {
      const file = await asset.getAttribute('data-asset-file')
      await expect(asset.locator('a')).toHaveAttribute('href', `https://github.com/TwoD97/LokLM/releases/download/v0.7.5/${file}`)
      await asset.locator('summary').click()
      const code = asset.locator('[data-checksum]')
      await expect(code).toBeVisible()
      expect((await code.textContent())?.trim()).toMatch(/^[a-f0-9]{64}$/i)
      await expect(asset.locator('details p')).toContainText(
        (await asset.getAttribute('data-asset-file'))!,
      )
    }
  })

  test('the card states version number and release date', async ({ page }) => {
    const card = page.locator('[data-download-card]')
    await expect(card).toContainText(/v\d+\.\d+\.\d+/)
    await expect(card.locator('time')).toHaveAttribute('datetime', '2026-12-29')
    await expect(card.locator('time')).toHaveText('29. Dezember 2026')
  })

  test('a Windows user agent gets the highlight ring on the windows card', async ({ page }) => {
    // fake a Windows browser before any page script runs
    await page.addInitScript(() => {
      Object.defineProperty(navigator, 'userAgentData', { value: { platform: 'Windows' } })
      Object.defineProperty(navigator, 'userAgent', {
        get: () => 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36',
      })
    })
    await page.goto('/?platform=windows#download')
    await expect(page.locator('[data-platform="windows"]')).toHaveClass(/ring-2/)
  })
})
