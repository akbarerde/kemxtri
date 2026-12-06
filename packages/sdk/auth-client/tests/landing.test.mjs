import assert from "node:assert/strict"
import { test } from "node:test"
import {
  oidcActivationUrl,
  oidcLoginUrl,
  safeLanding,
  showSignInFailure,
  withoutSignInFailure,
} from "../src/session/landing.ts"

test("a landing path is a plain path on this site", () => {
  for (const ok of ["/account", "/account?organizer=a#top", "/"]) {
    assert.equal(safeLanding(ok), ok)
  }
  const bad = [
    undefined,
    null,
    "",
    "account",
    "//evil.example",
    "/\\evil.example",
    "https://evil.example",
    "/api/auth/sign-out",
    "/api",
    "/a b",
    "/a\nb",
    "/café",
    `/${"a".repeat(512)}`,
  ]
  for (const value of bad)
    assert.equal(safeLanding(value), undefined, `${value}`)
})

test("sign-in links carry only a safe landing", () => {
  assert.equal(oidcLoginUrl(), "/api/auth/oidc/start")
  assert.equal(oidcLoginUrl("//evil.example"), "/api/auth/oidc/start")
  assert.equal(
    oidcLoginUrl("/account?organizer=abc"),
    "/api/auth/oidc/start?next=%2Faccount%3Forganizer%3Dabc"
  )
  assert.equal(
    oidcActivationUrl("/account"),
    "/api/auth/oidc/activate?next=%2Faccount"
  )
  assert.equal(
    oidcActivationUrl("https://x.example"),
    "/api/auth/oidc/activate"
  )
})

test("the failed sign-in notice never shows for a signed-in person", () => {
  assert.equal(showSignInFailure(false, "?oidcError=expired"), true)
  assert.equal(showSignInFailure(true, "?oidcError=expired"), false)
  assert.equal(showSignInFailure(false, "?other=1"), false)
  assert.equal(showSignInFailure(true, ""), false)
})

test("an old callback link loses its failure marker and keeps the rest", () => {
  assert.equal(
    withoutSignInFailure(
      "http://localhost:3002/sign-in?oidcError=expired&next=%2Faccount#x"
    ),
    "/sign-in?next=%2Faccount#x"
  )
  assert.equal(
    withoutSignInFailure("http://localhost:3002/sign-in?oidcError=a"),
    "/sign-in"
  )
  assert.equal(withoutSignInFailure("http://localhost:3002/account"), undefined)
})
