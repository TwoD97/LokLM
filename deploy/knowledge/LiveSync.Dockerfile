# Narrow official LiveSync sidecar. No locally invented CouchDB wire format.
FROM node:22-slim@sha256:e9f565d32859f0cbfb52125eafe8be39390f24dac302dc3cdf566e8ba3ab21ee AS build
RUN apt-get update && apt-get install -y --no-install-recommends git python3 make g++ ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /src
RUN git init && git remote add origin https://github.com/vrtmrz/obsidian-livesync.git && git fetch --depth 1 origin 5b57324bc72a6c7a330c280b876ae9c6f8e83221 && git checkout --detach FETCH_HEAD && git submodule update --init --recursive
# Use the upstream lock including its workspaces; avoid upstream Dockerfile's
# separate unlocked runtime npm install (npm edgesOut failure with npm 10.9.9).
RUN npm ci --legacy-peer-deps --no-audit --no-fund && npm run build -w self-hosted-livesync-cli

# Opt-in branch: BuildKit skips this branch for default builds. Legacy builders
# execute unused stages; require BuildKit for baseline build-work isolation.
FROM build AS note-owner-build
COPY note-owner-cli-patch/apply.py note-owner-cli-patch/NoteOwner.ts /owner-patch/
RUN python3 /owner-patch/apply.py /src --check && python3 /owner-patch/apply.py /src
# Vite transpilation is not a TypeScript check. Both are explicit, blocking gates.
RUN npm run check -w self-hosted-livesync-cli && npm run build -w self-hosted-livesync-cli

FROM node:22-slim@sha256:e9f565d32859f0cbfb52125eafe8be39390f24dac302dc3cdf566e8ba3ab21ee AS runtime-base
WORKDIR /app
USER 1000:1000
ENTRYPOINT ["node","/app/dist/index.cjs","/state","--settings","/state/settings.json","--vault","/vault"]
CMD ["daemon"]

FROM runtime-base AS note-owner
COPY --from=note-owner-build /src/node_modules ./node_modules
COPY --from=note-owner-build /src/src/apps/cli/dist ./dist
COPY --from=note-owner-build /src/LICENSE ./LIVESYNC-LICENSE
# Keep these ESM modules unbundled; fixed sibling paths and YAML provenance matter.
COPY note-owner/control-client.mjs note-owner/control.mjs note-owner/daemon.mjs \
     note-owner/inventory.mjs note-owner/mapper.mjs note-owner/mirror.mjs \
     note-owner/queue.mjs note-owner/runtime.mjs note-owner/settings-boundary.mjs \
     note-owner/socket-policy.mjs note-owner/socket-protocol.mjs note-owner/socket-server.mjs \
     note-owner/state.mjs /app/note-owner/
COPY note-identity/identity.mjs note-identity/yaml-header.mjs note-identity/yaml-provenance.json /app/note-identity/

# MUST remain last: baseline is the default image. BuildKit also isolates its work.
FROM runtime-base AS baseline
COPY --from=build /src/node_modules ./node_modules
COPY --from=build /src/src/apps/cli/dist ./dist
COPY --from=build /src/LICENSE ./LIVESYNC-LICENSE
