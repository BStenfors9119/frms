# frms — Privacy Policy

**Last updated:** 2026-12-14

This policy describes the personal data practices of **frms**, a desktop IDE
distributed by Soda Pop Systems LLC ("Soda Pop Systems", "we", "us"). It covers
the data the application itself sends or stores. It is the product privacy
policy referenced by the Windows Package Manager listing for
`SodaPopSystems.frms` and satisfies Windows Package Manager repository policy
1.5.1.

frms is **pre-release, internal-evaluation software** and its use is governed by
the Non-Disclosure & Evaluation Agreement accepted at first launch
([`_docs/NDA.md`](./NDA.md)).

## Data controller & contact

- **Controller:** Soda Pop Systems LLC
- **Contact for privacy requests (access, correction, deletion):**
  admin@sodapopsystems.com

## 1. Telemetry and diagnostics

To measure adoption and fix defects, frms sends small, **anonymous** JSON events
over HTTPS to its telemetry endpoint. The endpoint is operated as described in
section 4.

### 1.1 What is always sent (essential)

One event when the app is first **installed**, and one each time it is
**opened**. This is the adoption/licensing count and is **not** covered by the
opt-out in section 1.4. Each event carries only:

- an **anonymous install id** — a locally generated random value, not derived
  from any hardware identifier and not linked to a person or account;
- the app **version**, **operating system**, and **CPU architecture**;
- a timestamp.

### 1.2 What is sent unless you opt out (optional)

On by default, and silenced immediately when you opt out:

- **Coarse feature usage** — e.g. which kinds of panes or sessions are opened and
  which AI tool/model family is used, expressed as fixed labels and counts;
- **Error and crash diagnostics** — an error category plus a **scrubbed,
  truncated** message. Before any free-form text leaves your machine, your home
  directory is replaced with `~` (removing your username and local paths) and
  credential-shaped tokens are redacted.

### 1.3 What is never sent

frms never transmits your name, account, email, hostname, usernames, file or
project names or paths, file contents, prompts or chat contents, database
contents, API keys, OAuth tokens, or any other personal or project information.

### 1.4 How to turn optional data off

- In the app: **Profile → Privacy → uncheck "Share anonymous usage data."**
- Before launch: set `DO_NOT_TRACK=1` or `FRMS_NO_TELEMETRY=1`.

Essential install/open counts continue regardless; all optional usage and
diagnostic data stops the moment either control is set.

## 2. Data you provide to third-party services you configure

frms is a developer tool that connects, **at your direction**, to services you
configure. Data sent to these services is governed by **their** policies, and
for them **you** are the controller:

- **AI agent / chat panes** — drive a local AI command-line tool that you
  choose and install. Supported CLIs include **Claude Code** (`claude`, by
  Anthropic), **Devin/Windsurf** (`devin`), and the **Gemini CLI** (`gemini`, by
  Google). Any prompt or project content you submit through a pane is sent to,
  and processed by, that tool's provider under **their** terms. frms does not
  route this content through, or copy it to, Soda Pop Systems.
- **Database panel** — connects directly to the databases you configure; query
  data stays between frms and those databases.

## 3. Credentials and local data

Credentials (for example the Claude Code OAuth token) and your settings, notes,
and session state are stored **locally** on your machine in the application's
configuration directory. They are **not** transmitted to Soda Pop Systems and
are not included in telemetry (see 1.3). Removing the application's
configuration directory deletes this local data.

## 4. Who processes the telemetry, and network/IP handling

Telemetry events are received by a backend endpoint
(`api.thesportsremote.com`) operated on Soda Pop Systems' behalf. As with any
internet request, the receiving server observes the **source IP address** of the
connection at the transport layer.

- **IP handling:** The telemetry application does **not** record or store the
  source IP address alongside telemetry events, and never links it to the
  anonymous install id. As is standard for any internet service, the hosting
  infrastructure's load-balancer and access logs may transiently record
  connection metadata, including the source IP, for reliability and abuse
  prevention. These logs are kept only for the short period in section 5 and are
  not used to identify users.
- **Hosting / sub-processor:** The endpoint runs on **Google Cloud Platform**
  (Google Kubernetes Engine). Google acts as a hosting sub-processor under
  Google Cloud's data-processing terms. No third-party analytics provider
  receives the telemetry.
- Installer downloads are served by **GitHub**, which independently logs request
  metadata under GitHub's privacy statement.

## 5. Retention and deletion

- **Telemetry events:** retained for up to **12 months**, then deleted.
- **Infrastructure/access logs** (including any transient source-IP records):
  retained for up to **30 days**, then deleted.
- **Deletion requests:** Because events are anonymous and carry no account
  identifier, we cannot locate an individual's events by name. You may delete
  the local anonymous install id at any time by removing the `telemetry_id` file
  in the application's configuration directory. For any other request, contact
  admin@sodapopsystems.com.

## 6. Legal basis and audience

frms is distributed to a limited audience for evaluation under NDA. Telemetry is
collected on the basis of legitimate interest in adoption measurement and defect
diagnosis, is anonymous, and is minimized as described above. The product is not
directed to children.

## 7. Changes

We will update this policy as the product changes and revise the "Last updated"
date above. Material changes affecting what is collected will be reflected in the
in-app notice.

## 8. Contact

Soda Pop Systems LLC — admin@sodapopsystems.com
