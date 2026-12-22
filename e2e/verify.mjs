#!/usr/bin/env node
// End-to-end check of the company lookup against a running Attricat worktree
// stack and the real registers. It needs:
//
//   just pack
//   ATTRICAT_WORKTREE=<attricat checkout> node e2e/verify.mjs
//
// The Attricat API must reach the internet. A run asks the Polish register
// about three numbers and VIES about one; answers are remembered for the day,
// so repeated runs on one day cost nothing more. The numbers belong to large
// public companies, and the checks look at the shape of the answers, not at
// what the registers say about them.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const here = fileURLToPath(new URL('../', import.meta.url));
const worktree = process.env.ATTRICAT_WORKTREE;
assert(worktree, 'set ATTRICAT_WORKTREE to the Attricat checkout whose stack is running');
const env = Object.fromEntries(
  readFileSync(`${worktree}/.env`, 'utf8')
    .split('\n')
    .filter((line) => /^[A-Z_]+=/.test(line))
    .map((line) => {
      const index = line.indexOf('=');
      return [line.slice(0, index), line.slice(index + 1).replace(/^"|"$/g, '')];
    }),
);
const apiUrl = process.env.ATTRICAT_API_URL ?? env.ATTRICAT_API_URL;
const manifest = JSON.parse(readFileSync(`${here}manifest.json`, 'utf8'));
const extensionId = manifest.attricat.id;
const archive = `${here}dist/${extensionId}-${manifest.version}.tar.zst`;
const suffix = Date.now().toString(36);
const step = (message) => console.log(`\n▸ ${message}`);
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** A NIP in the Polish register, written the way people type it. */
const POLISH_NIP = '774-000-14-54';
/** A second NIP in the register, for the record action. */
const OTHER_POLISH_NIP = '5260250995';
/** A NIP with a valid check digit that the register does not know. */
const UNKNOWN_NIP = '1111111111';
/** A VAT number of another member state. */
const EU_VAT_NUMBER = 'IE6388047V';

// ---- HTTP helpers -------------------------------------------------------------

const cookies = {};
const api = async (method, path, body, { expect = [200, 201, 202, 204], raw } = {}) => {
  const headers = { cookie: Object.entries(cookies).map(([name, value]) => `${name}=${value}`).join('; ') };
  if (cookies.attricat_csrf) headers['x-attricat-csrf'] = cookies.attricat_csrf;
  let payload;
  if (raw) {
    payload = raw.body;
    headers['content-type'] = raw.contentType;
  } else if (body !== undefined) {
    payload = JSON.stringify(body);
    headers['content-type'] = 'application/json';
  }
  const response = await fetch(`${apiUrl}${path}`, { method, headers, body: payload });
  for (const cookie of response.headers.getSetCookie()) {
    const [pair] = cookie.split(';');
    const [name, value] = pair.split('=');
    cookies[name] = value;
  }
  const text = await response.text();
  const parsed = text ? (() => { try { return JSON.parse(text); } catch { return text; } })() : null;
  if (!expect.includes(response.status)) throw new Error(`${method} ${path} -> ${response.status}: ${text.slice(0, 500)}`);
  return parsed;
};

// ---- scenario -------------------------------------------------------------------

step('sign in');
const owner = env.ATTRICAT_BOOTSTRAP_OWNER_EMAIL ?? 'owner@example.test';
const password = readFileSync(`${worktree}/.secrets/bootstrap_owner_password`, 'utf8').trim();
await api('POST', '/auth/login', { login_identifier: 'default.local', email: owner, password });

step('side-load the extension, grant and enable it');
const installed = (await api('GET', '/extensions')).items;
if (installed.some((item) => item.extension_id === extensionId)) {
  await api('POST', `/extensions/${extensionId}/disable`, undefined, { expect: [200, 409, 422] });
  await api('DELETE', `/extensions/${extensionId}`);
}
await api('POST', '/extensions/sideload', undefined, { raw: { body: readFileSync(archive), contentType: 'application/zstd' } });
for (const capability of manifest.permissions) {
  await api('POST', `/extensions/${extensionId}/grants`, { grant_kind: 'capability', grant_id: capability });
}
for (const rule of manifest.host_permissions) {
  await api('POST', `/extensions/${extensionId}/grants`, { grant_kind: 'host_permission', grant_id: rule.id });
}
await api('POST', `/extensions/${extensionId}/enable`);
const installation = (await api('GET', `/extensions/${extensionId}`)).installation;
assert.equal(installation.state, 'enabled');

step('create a company blueprint that lists both assists and the action');
const context = (await api('GET', '/contexts')).items.find((item) => item.code === 'default');
const blueprintCode = `nip_company_${suffix}`;
const created = await api('POST', '/blueprints', {
  definition: `format_version: 1
code: ${blueprintCode}
name: Company ${suffix}
kind: record
views:
  dropdown_option: {type: dropdown_option, fields: [name]}
  detail:
    type: stack
    extensions: [${extensionId}/company, ${extensionId}/registry-numbers, ${extensionId}/fill-from-register]
attributes:
  - {code: nip, value_type: string}
  - {code: name, value_type: string}
  - {code: street, value_type: string}
  - {code: post_code, value_type: string}
  - {code: city, value_type: string}
  - {code: regon, value_type: string}
  - {code: krs, value_type: string}
`,
});
const blueprint = created.blueprint;
await api('POST', `/blueprints/${blueprint.id}/versions/${blueprint.version}/publish`);

const assist = async (id, values, edited = []) => {
  // The first call compiles the component, which can outlast the form's
  // three seconds; the form would simply ask again on the next change.
  for (let attempt = 0; ; attempt += 1) {
    const answer = await api('POST', '/records/form-assist', {
      extension_id: extensionId,
      id,
      blueprint_id: blueprint.id,
      blueprint_version: blueprint.version,
      values,
      edited,
    });
    if (answer.outcome === 'answered') return Object.fromEntries(answer.proposals.map((item) => [item.attribute_code, item]));
    assert(attempt < 5, `form assist ${id}: ${JSON.stringify(answer)}`);
    await sleep(1000);
  }
};

step('both assists are offered for the blueprint');
const offered = (await api('GET', `/records/form-assists?blueprint_id=${blueprint.id}&blueprint_version=${blueprint.version}`)).assists;
assert.deepEqual(offered.map((item) => item.id).sort(), ['company', 'registry-numbers']);

step('a NIP proposes the name and the address in separate fields');
const company = await assist('company', { nip: POLISH_NIP });
assert.deepEqual(Object.keys(company).sort(), ['city', 'name', 'post_code', 'street']);
assert.match(company.post_code.value, /^\d{2}-\d{3}$/);
assert(company.name.value.length > 2 && company.city.value.length > 1 && company.street.value.length > 1);
assert(!company.street.value.includes(company.post_code.value), 'the street holds no post code');
assert.match(company.name.note, /^Polish VAT register, status: \S+/);
console.log(`  ${JSON.stringify(Object.fromEntries(Object.entries(company).map(([code, item]) => [code, item.value])))}`);
console.log(`  note: ${company.name.note}`);

step('the registry numbers assist proposes REGON and KRS');
const numbers = await assist('registry-numbers', { nip: POLISH_NIP });
assert.match(numbers.regon.value, /^(\d{9}|\d{14})$/);
assert.match(numbers.krs.value, /^\d{10}$/);

step('a field the person edited and a field already right are left alone');
const kept = await assist('company', { nip: POLISH_NIP, city: 'Elsewhere', post_code: company.post_code.value }, ['city']);
assert.deepEqual(Object.keys(kept).sort(), ['name', 'street']);

step('an unfinished, a mistyped and an unknown NIP propose nothing');
assert.deepEqual(await assist('company', { nip: '77400014' }), {});
assert.deepEqual(await assist('company', { nip: '7740001455' }), {});
assert.deepEqual(await assist('company', { nip: null }), {});
assert.deepEqual(await assist('company', { nip: UNKNOWN_NIP }), {});

step('an EU VAT number is looked up in VIES');
const foreign = await assist('company', { nip: EU_VAT_NUMBER });
assert(foreign.name?.value.length > 2, `VIES proposed ${JSON.stringify(foreign)}`);
assert.equal(foreign.name.note, "VIES, the EU's VAT number register");
console.log(`  ${JSON.stringify(Object.fromEntries(Object.entries(foreign).map(([code, item]) => [code, item.value])))}`);

// ---- record action ---------------------------------------------------------------

const scalar = (code, value) => ({ kind: 'scalar', attribute_code: code, context_id: context.id, value });
const attributes = Object.fromEntries(
  (await api('GET', `/blueprints/${blueprint.id}/versions/${blueprint.version}`)).attributes.map((attribute) => [attribute.id, attribute.code]),
);
const values = async (recordId) => {
  const current = (await api('GET', `/records/${recordId}/values/current`)).items;
  return Object.fromEntries(
    current.filter((value) => value.context_id === context.id && value.active !== false).map((value) => [attributes[value.attribute_id], value.value]),
  );
};
const record = async (recordValues) =>
  (await api('POST', '/records', { blueprint: { code: blueprintCode }, values: recordValues })).id;
const fill = (recordId, locale = 'en') =>
  api('POST', `/extensions/${extensionId}/fill-from-register/command`, {
    release_id: installation.installed_release_id,
    command_id: 'fill-record-action',
    payload: {
      context_version: 1,
      action_id: 'fill-from-register',
      outlet: 'record_action',
      blueprint_id: blueprint.id,
      blueprint_version: blueprint.version,
      context_id: null,
      record_ids: [recordId],
      locale,
    },
  });
const result = (answer) => answer.payload ?? answer.response ?? answer;

step('the action fills a saved record and replaces a stale value');
const saved = await record([scalar('nip', OTHER_POLISH_NIP), scalar('city', 'Stale')]);
const filled = result(await fill(saved));
assert.equal(filled.notification.severity, 'success', JSON.stringify(filled));
assert.equal(filled.notification.message, 'Fields filled from the register: 6.');
assert.equal(filled.refresh, true);
const after = await values(saved);
assert.match(after.post_code, /^\d{2}-\d{3}$/);
assert.notEqual(after.city, 'Stale');
assert(after.name && after.street && after.regon && after.krs);
assert.equal(after.nip, OTHER_POLISH_NIP, 'the number itself is not rewritten');
console.log(`  ${JSON.stringify(after)}`);

step('a second run changes nothing, and answers in Polish');
const again = result(await fill(saved, 'pl'));
assert.equal(again.notification.severity, 'info');
assert.equal(again.notification.message, 'Rekord jest zgodny z rejestrem.');
assert.equal(again.refresh, false);

step('records without a usable number get a warning and no write');
const empty = await record([scalar('name', 'No number')]);
assert.equal(result(await fill(empty)).notification.message, 'Enter a tax number in the NIP field first.');
const mistyped = await record([scalar('nip', '123'), scalar('name', 'Mistyped')]);
assert.equal(result(await fill(mistyped)).notification.message, '“123” is not a valid NIP or EU VAT number.');
const unknown = await record([scalar('nip', UNKNOWN_NIP), scalar('name', 'Unknown')]);
const notFound = result(await fill(unknown));
assert.equal(notFound.notification.severity, 'warning');
assert.equal(notFound.notification.message, 'The register has no company with this number.');
assert.deepEqual(await values(unknown), { nip: UNKNOWN_NIP, name: 'Unknown' });

console.log('\nAll checks passed');
