const assert = require('node:assert/strict');
const { createHmac, generateKeySync } = require('node:crypto');
const { test } = require('node:test');
const { inspect } = require('node:util');
const { activities, attempts } = require('./f05-03-ticket-holders.json');

const secret = generateKeySync('hmac', { length: 256 });
const { existingBuyer, newBuyer, guest, otherIssuer } = attempts;

// Fixture-only policy. The holder payload is sensitive even before persistence.
function normalizeHolder(input) {
  if (typeof input?.fullName !== 'string' || /[\p{Cc}\p{Zl}\p{Zp}]/u.test(input.fullName)) {
    return null;
  }

  const fullName = input.fullName.trim().normalize('NFC');
  const visibleCharacter = /[^\p{Default_Ignorable_Code_Point}\p{C}\p{M}\p{Z}\u2800]/u;
  if (!visibleCharacter.test(fullName)) return null;

  if (input.hasNik === true) {
    if (typeof input.nik !== 'string') return null;
    const number = input.nik.trim();
    if (!/^[0-9]{16}$/.test(number)) return null;
    return { fullName, kind: 'NIK', issuingCountry: null, number };
  }

  if (input.hasNik !== false || input.nik != null) return null;
  const { issuingCountry, number } = input.passport ?? {};
  if (typeof issuingCountry !== 'string' || typeof number !== 'string') return null;
  const country = issuingCountry.trim();
  const passport = number.trim();
  if (!/^[A-Za-z]{2}$/.test(country) || !/^[A-Za-z0-9]+$/.test(passport)) return null;
  return {
    fullName,
    kind: 'PASSPORT',
    issuingCountry: country.toUpperCase(),
    number: passport.toUpperCase(),
  };
}

function protectedKey(activityId, { kind, issuingCountry, number }, key = secret) {
  const tuple = ['kemxtri:ticket-holder:v1', activityId.toLowerCase(), kind, issuingCountry, number];
  return createHmac('sha256', key).update(JSON.stringify(tuple), 'utf8').digest('hex');
}

function validDistinctHolders(activityId, ticketCount, rows) {
  if (ticketCount < 1 || rows.length !== ticketCount) return false;
  const holders = rows.map(normalizeHolder);
  if (holders.includes(null)) return false;
  const keys = holders.map((holder) => protectedKey(activityId, holder));
  return new Set(keys).size === ticketCount;
}

function newFixtureRegistry() {
  const activeKeys = new Set();
  return {
    tryClaim(activityId, attempt) {
      const holder = normalizeHolder(attempt.holder);
      if (holder === null) return { outcome: 'invalid_holder' };
      const key = protectedKey(activityId, holder);
      if (activeKeys.has(key)) {
        return {
          outcome: 'conflict',
          message: 'Peserta ini sudah memiliki klaim aktif untuk Activity ini.',
        };
      }
      activeKeys.add(key);
      return { outcome: 'accepted' };
    },
  };
}

test('UAT-064 memvalidasi satu Ticket Holder per baris tanpa mensyaratkan akun peserta', () => {
  const holders = [existingBuyer.holder, guest];
  assert.ok(validDistinctHolders(activities.first, 2, holders));
  assert.ok(!validDistinctHolders(activities.first, 1, holders));
  assert.ok(!validDistinctHolders(activities.first, 3, holders));
  assert.ok(!validDistinctHolders(activities.first, 0, []));
  assert.ok(!validDistinctHolders(activities.first, 2, [guest, null]));
  const registry = newFixtureRegistry();
  for (const holder of holders) {
    assert.deepEqual(registry.tryClaim(activities.first, { ...existingBuyer, holder }), { outcome: 'accepted' });
  }
});

test('normalisasi nama mempertahankan aksara, tanda baca dan kapitalisasi', () => {
  const normalized = normalizeHolder({ ...guest, fullName: "  Rene\u0301 O’Contoh  " });
  assert.ok(normalized?.fullName === "René O’Contoh");
});

test('validasi menolak nama kosong atau multibaris dan baris tanpa pemegang tunggal', () => {
  for (const fullName of [undefined, 1, '   ', 'Contoh\nSintetis', 'Contoh\u2028Sintetis']) {
    assert.ok(normalizeHolder({ ...guest, fullName }) === null);
  }
  assert.ok(normalizeHolder([guest, otherIssuer]) === null);
});

test('nama harus berisi karakter terlihat dan boleh mengandung penyambung aksara', () => {
  for (const fullName of [
    ' \u200B\u200D ',
    '\u2060\u3164',
    '\u00AD\u00A0\u034F',
    '\u0301',
    '\u2800',
    '\u2800\u200D',
  ]) {
    assert.ok(normalizeHolder({ ...guest, fullName }) === null);
  }
  const fullName = 'نمونه\u200Cآزمایشی';
  assert.ok(normalizeHolder({ ...guest, fullName })?.fullName === fullName);
});

test('UAT-065 klaim bentrok lintas akun dan jenis tiket walau nama berbeda', () => {
  assert.notEqual(existingBuyer.buyerRef, newBuyer.buyerRef);
  assert.notEqual(existingBuyer.ticketTypeRef, newBuyer.ticketTypeRef);
  const registry = newFixtureRegistry();
  assert.equal(registry.tryClaim(activities.first, existingBuyer).outcome, 'accepted');
  assert.equal(registry.tryClaim(activities.first, newBuyer).outcome, 'conflict');
});

test('validasi menolak dua baris rombongan dengan acuan orang yang sama', () => {
  const rows = [existingBuyer.holder, newBuyer.holder];
  assert.ok(!validDistinctHolders(activities.first, 2, rows));
});

test('peserta yang sama dapat diklaim di dua Activity', () => {
  const registry = newFixtureRegistry();
  assert.equal(registry.tryClaim(activities.first, existingBuyer).outcome, 'accepted');
  assert.equal(registry.tryClaim(activities.second, newBuyer).outcome, 'accepted');
  assert.equal(registry.tryClaim(activities.first, newBuyer).outcome, 'conflict');
});

test('UAT-066 memilih NIK walau paspor disediakan dan mempertahankan nol awal', () => {
  const holder = normalizeHolder(existingBuyer.holder);
  assert.equal(holder?.kind, 'NIK');
  assert.equal(holder.issuingCountry, null);
  assert.ok(holder.number === existingBuyer.holder.nik);
  assert.ok(protectedKey(activities.first, holder) === protectedKey(activities.first, normalizeHolder(newBuyer.holder)));
});

test('NIK wajib valid jika dimiliki dan deklarasi yang bertentangan ditolak', () => {
  for (const nik of [undefined, 42, { trim: 'contoh' }, '000000000000042', '00000 0000000042', '００００００００００００００４２']) {
    assert.ok(normalizeHolder({ ...existingBuyer.holder, nik }) === null);
  }
  assert.ok(normalizeHolder({ ...existingBuyer.holder, hasNik: false }) === null);
  assert.ok(normalizeHolder({ ...guest, hasNik: 'false' }) === null);
});

test('UAT-067 menormalkan negara/nomor paspor dan membedakan penerbit', () => {
  const registry = newFixtureRegistry();
  const samePassport = { ...guest, passport: { issuingCountry: ' SG ', number: '00SYNTHETICP' } };
  assert.ok(normalizeHolder(guest)?.number === '00SYNTHETICP');
  assert.equal(registry.tryClaim(activities.first, { holder: guest }).outcome, 'accepted');
  assert.equal(registry.tryClaim(activities.first, { holder: samePassport }).outcome, 'conflict');
  assert.equal(registry.tryClaim(activities.first, { holder: otherIssuer }).outcome, 'accepted');
});

test('paspor tanpa negara atau nomor literal yang valid ditolak', () => {
  for (const passport of [
    undefined,
    { number: guest.passport.number },
    { issuingCountry: 'SG' },
    { issuingCountry: 'SGP', number: guest.passport.number },
    { issuingCountry: 'ＳＧ', number: guest.passport.number },
    { issuingCountry: 'SG', number: '00 SYNTHETICP' },
    { issuingCountry: 'SG', number: '00-SYNTHETICP' },
    { issuingCountry: 'SG', number: '00SYNTHETICſ' },
  ]) {
    assert.ok(normalizeHolder({ ...guest, passport }) === null);
  }
});

test('kunci pencocokan dipisahkan menurut Activity, jenis identitas dan rahasia', () => {
  const holder = normalizeHolder(existingBuyer.holder);
  const passport = normalizeHolder({
    ...guest,
    passport: { issuingCountry: 'SG', number: holder.number },
  });
  const key = protectedKey(activities.first, holder);
  assert.ok(/^[a-f0-9]{64}$/.test(key));
  assert.ok(key === protectedKey(activities.first.toUpperCase(), holder));
  assert.ok(key !== protectedKey(activities.second, holder));
  assert.ok(key !== protectedKey(activities.first, passport));
  assert.ok(key !== protectedKey(activities.first, holder, generateKeySync('hmac', { length: 256 })));
});

test('hasil benturan NIK dan paspor memiliki redaksi yang sama di JSON dan debug', () => {
  const registry = newFixtureRegistry();
  const passportAttempt = { ...existingBuyer, holder: guest };
  registry.tryClaim(activities.first, existingBuyer);
  registry.tryClaim(activities.first, passportAttempt);
  const expected = {
    outcome: 'conflict',
    message: 'Peserta ini sudah memiliki klaim aktif untuk Activity ini.',
  };
  for (const attempt of [newBuyer, { ...newBuyer, holder: guest }]) {
    const result = registry.tryClaim(activities.first, attempt);
    assert.ok(JSON.stringify(result) === JSON.stringify(expected));
    assert.ok(inspect(result, { showHidden: true }) === inspect(expected, { showHidden: true }));
  }
});
