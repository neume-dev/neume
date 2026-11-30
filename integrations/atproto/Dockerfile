FROM node:22.22.3-bookworm-slim@sha256:e21fc383b50d5347dc7a9f1cae45b8f4e2f0d39f7ade28e4eef7d2934522b752
WORKDIR /opt/neume-pds
COPY package.json package-lock.json ./
RUN npm ci --include=dev --no-fund --no-audit
COPY test/pds-server.mjs ./pds-server.mjs
USER node
EXPOSE 2583
CMD ["node", "pds-server.mjs"]
