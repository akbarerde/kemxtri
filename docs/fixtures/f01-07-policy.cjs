// Reference policy for synthetic F01-07 facts supplied by trusted adapters.
function legacyCandidate({ kind, role }) {
  if (![null, 'owner', 'staff'].includes(role)) return 'review';
  switch (kind) {
    case 'internal':
      return { owner: 'platform-admin-candidate', staff: 'internal-staff-candidate' }[role] ?? 'review';
    case 'organizer':
      return 'profile-review';
    case 'organizerStaff':
      return 'assignment-review';
    case 'attendee':
      return 'customer-candidate';
    default:
      return 'review';
  }
}

function isId(value) {
  return typeof value === 'string' && value.length > 0 && value === value.trim();
}

function recoveryStep(state, { event, user, caseId, generation }) {
  if (user !== state.user || !isId(caseId) || !Number.isSafeInteger(generation) || generation < 1) return state;
  if (event === 'authorize-recovery') {
    if (state.phase !== 'active' || caseId === state.caseId || generation !== state.generation + 1) {
      return state;
    }
    return { ...state, phase: 'verify-owner', caseId, caseGeneration: generation };
  }
  if (caseId !== state.caseId || generation !== state.caseGeneration) return state;
  switch (state.phase) {
    case 'verify-owner':
      return event === 'owner-verified' ? { ...state, phase: 'revoke', generation } : state;
    case 'revoke':
      return event === 'sessions-and-factors-revoked' ? { ...state, phase: 'enroll' } : state;
    case 'enroll':
      return event === 'separate-passkeys-enrolled' ? { ...state, phase: 'active' } : state;
    default:
      return state;
  }
}

function hasPasskeyProof(state, { session, factors }) {
  const caseValid = state.generation === 1 ? state.caseId === null : isId(state.caseId);
  if (!caseValid || state.phase !== 'active' || session.uv !== true || session.caseId !== state.caseId ||
      !isId(session.factor) || !Array.isArray(factors)) return false;
  const active = factors.filter(factor =>
    factor?.active === true && factor.user === state.user && factor.generation === state.generation &&
    factor.caseId === state.caseId && isId(factor.id) && isId(factor.device)
  );
  const used = active.find(factor => factor.id === session.factor);
  return Boolean(used && active.some(other =>
    other.id !== used.id && other.device !== used.device
  ));
}

function isPermissionList(permissions) {
  return Array.isArray(permissions) && permissions.every(permission => typeof permission === 'string');
}

function authorize({ actor, selected, resource, action, state, auth }) {
  if (!isId(actor.id) || actor.linked !== true || actor.enabled !== true ||
      auth.session.valid !== true ||
      state.user !== actor.id || auth.session.user !== actor.id ||
      !Number.isSafeInteger(state.generation) || state.generation < 1 || auth.session.generation !== state.generation) {
    return 'deny-identity';
  }
  let requiresMfa;
  switch (action) {
    case 'purchase.read':
      return resource.user === actor.id ? 'allow' : 'deny-scope';
    case 'console.work':
    case 'studio.work':
      if (!isPermissionList(actor.internal) || !actor.internal.includes(action)) return 'deny-scope';
      requiresMfa = true;
      break;
    case 'activity.draft':
    case 'activity.publish':
    case 'bank.change':
    case 'payout.request':
    case 'gate.scan': {
      if (!isId(selected)) return 'deny-scope';
      const membership = actor.memberships?.[selected];
      if (membership?.active !== true || typeof membership.approved !== 'boolean' ||
          resource.organizer !== selected || !isPermissionList(membership.actions)) return 'deny-scope';
      const activityRequired = action === 'activity.publish' || action === 'payout.request' || action === 'gate.scan';
      if (activityRequired && !isId(resource.activity)) return 'deny-scope';
      if (action === 'gate.scan') {
        if (!isId(resource.gate) || !Array.isArray(actor.assignments) || !actor.assignments.some(assignment =>
          assignment?.active === true && assignment.organizer === selected && assignment.activity === resource.activity &&
          assignment.gate === resource.gate && isPermissionList(assignment.actions) && assignment.actions.includes(action)
        )) return 'deny-scope';
      } else if (!membership.actions.includes(action)) {
        return 'deny-scope';
      }
      if (['activity.publish', 'bank.change', 'payout.request'].includes(action) && !membership.approved) {
        return 'deny-scope';
      }
      requiresMfa = membership.approved && membership.actions.some(permission =>
        permission === 'bank.change' || permission === 'payout.request'
      );
      break;
    }
    default:
      return 'deny-scope';
  }
  return !requiresMfa || hasPasskeyProof(state, auth) ? 'allow' : 'deny-mfa';
}

function run(fixture) {
  const counts = { legacy: 0, access: 0, mfa: 0, recovery: 0 };
  const ids = new Set();
  function check(group, id, actual, expected) {
    if (ids.has(id)) throw new Error(`Duplicate case ${id}`);
    ids.add(id);
    if (actual !== expected) throw new Error(`${id}: expected ${expected}, received ${actual}`);
    counts[group] += 1;
  }
  function checkAccess(group, [id, actor, selected, resource, action, auth, expected], state) {
    if (!Object.hasOwn(fixture.actors, actor) || !Object.hasOwn(fixture.resources, resource) ||
        !Object.hasOwn(fixture.authentication, auth)) throw new Error(`Unknown facts in ${id}`);
    const account = fixture.actors[actor];
    const evidence = fixture.authentication[auth];
    check(group, id, authorize({
      actor: account, selected, resource: fixture.resources[resource], action,
      state: state ?? { user: account.id, generation: evidence.generation, phase: 'active', caseId: null },
      auth: {
        session: { user: account.id, caseId: null, ...evidence.session },
        factors: Array.isArray(evidence.factors) ? evidence.factors.map(factor => (
          { user: account.id, caseId: null, ...factor }
        )) : evidence.factors,
      },
    }), expected);
  }
  for (const [id, kind, role, expected] of fixture.legacy) {
    check('legacy', id, legacyCandidate({ kind, role }), expected);
  }
  for (const [group, cases] of [['access', fixture.access], ['mfa', fixture.mfa]]) {
    for (const test of cases) checkAccess(group, test);
  }
  let state = { user: fixture.actors.staff.id, phase: 'active', generation: 1, caseId: null };
  for (const [id, event, user, caseId, generation, expected] of fixture.recovery) {
    if (event === 'access') {
      checkAccess('recovery', [id, 'staff', null, 'app', 'console.work', expected.auth, expected.decision], state);
      continue;
    }
    state = recoveryStep(state, { event, user, caseId, generation });
    check('recovery', id, `${state.phase}:${state.generation}`, expected);
  }
  return counts;
}

module.exports = { run };
if (require.main === module) console.log(JSON.stringify(run(require('./f01-07-policy.json'))));
