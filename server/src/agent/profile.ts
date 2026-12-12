import type { EntityManager } from '@mikro-orm/sql'
import type { UserId } from '../db/ids.ts'
import { AgentProfile } from '../db/entities/AgentProfile.ts'
import { User } from '../db/entities/User.ts'

// What a person set up, with the key itself kept out of every answer.
export type ProfileView = {
  displayName: string
  instructions: string | null
  model: string
  baseUrl: string | null
  hasKey: boolean
}

// What a run needs to call a model. It never leaves this process.
export type Credentials = {
  model: string
  baseUrl: string
  key: string
}

export type Settings = {
  displayName: string
  instructions: string | null
  model: string
  baseUrl: string | null
  // A string sets the key, null clears it, and an absent field keeps it.
  key?: string | null
}

function view(profile: AgentProfile): ProfileView {
  return {
    displayName: profile.displayName,
    instructions: profile.instructions ?? null,
    model: profile.model,
    baseUrl: profile.baseUrl ?? null,
    hasKey: (profile.keyEnc ?? '') !== '',
  }
}

// A device with no profile reads as an empty one, so the dialog opens on blanks and not on an error.
async function existing(em: EntityManager, owner: UserId): Promise<AgentProfile | null> {
  return em.fork().findOne(AgentProfile, { userId: owner })
}

// The key as stored, for the device's own page. Every other answer leaves it out.
export async function deviceKey(em: EntityManager, owner: UserId): Promise<string> {
  const profile = await existing(em, owner)

  return profile?.keyEnc ?? ''
}

export async function readProfile(em: EntityManager, owner: UserId): Promise<ProfileView> {
  const profile = await existing(em, owner)

  if (profile !== null) {
    return view(profile)
  }

  const user = await em.fork().findOne(User, { id: owner })

  return {
    displayName: user?.displayName ?? '',
    instructions: null,
    model: '',
    baseUrl: null,
    hasKey: false,
  }
}

export async function writeProfile(
  em: EntityManager,
  owner: UserId,
  settings: Settings,
): Promise<ProfileView> {
  const scoped = em.fork()
  const now = new Date()
  const profile =
    (await scoped.findOne(AgentProfile, { userId: owner })) ??
    scoped.create(AgentProfile, {
      userId: owner,
      displayName: settings.displayName,
      instructions: null,
      model: '',
      baseUrl: null,
      keyEnc: null,
      createdAt: now,
      updatedAt: now,
    })

  profile.displayName = settings.displayName
  profile.instructions = settings.instructions
  profile.model = settings.model
  profile.baseUrl = settings.baseUrl

  // An absent field keeps the stored key, so the dialog can leave the box blank.
  if (settings.key !== undefined) {
    profile.keyEnc = settings.key
  }

  scoped.persist(profile)
  await scoped.flush()

  return view(profile)
}

// A run needs all three, and says which one is missing.
export async function credentials(em: EntityManager, owner: UserId): Promise<Credentials | null> {
  const profile = await existing(em, owner)
  const key = profile?.keyEnc ?? ''
  const baseUrl = profile?.baseUrl ?? ''
  const model = profile?.model ?? ''

  if (key === '' || baseUrl === '' || model === '') {
    return null
  }

  return { model, baseUrl, key }
}
