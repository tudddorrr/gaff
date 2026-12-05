FROM node:26-slim AS build

WORKDIR /app

RUN npm install -g pnpm@12

COPY server/package.json server/pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile

COPY server/ ./
RUN pnpm build


FROM node:26-slim AS runtime

ARG GAFF_PORT=8787

ENV NODE_ENV=production \
    GAFF_DATA_DIR=/data \
    GAFF_HOST=0.0.0.0 \
    GAFF_PORT=${GAFF_PORT}

WORKDIR /app

COPY --from=build /app/node_modules ./node_modules
COPY --from=build /app/dist ./dist
COPY --from=build /app/package.json ./package.json
COPY --from=build /app/migrations ./migrations

RUN mkdir -p /data && chown node:node /data

USER node
VOLUME /data
EXPOSE ${GAFF_PORT}

HEALTHCHECK --interval=10s --timeout=3s --start-period=5s \
  CMD node -e "fetch('http://127.0.0.1:'+process.env.GAFF_PORT+'/health').then(r=>process.exit(r.ok?0:1)).catch(()=>process.exit(1))"

CMD ["node", "dist/main.js"]
