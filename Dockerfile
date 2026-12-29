# Runtime relay Bejanjang Lok. Versi dikunci, jangan latest.
FROM oven/bun:1.4.2-alpine
WORKDIR /app
COPY package.json ./
COPY src ./src
USER bun
ENV PORT=8787
EXPOSE 8787
CMD ["bun", "src/index.ts"]
