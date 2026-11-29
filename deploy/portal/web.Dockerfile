FROM node:26-slim

RUN npm install --global corepack@0.36.0 && corepack enable \
    && install -d -o node -g node /data /workspace \
    && touch /data/.keep && chown node:node /data/.keep
WORKDIR /workspace
COPY --chown=node:node . .

USER node
RUN pnpm install --frozen-lockfile --filter main...
RUN pnpm --filter main build

ENV NODE_ENV=production HOST=0.0.0.0 PORT=3001
EXPOSE 3001
WORKDIR /workspace/apps/web/main
CMD ["pnpm", "--filter", "main", "start"]
