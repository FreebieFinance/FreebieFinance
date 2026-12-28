FROM node:24-alpine
LABEL org.opencontainers.image.source=https://github.com/FreebieFinance/FreebieFinance
LABEL org.opencontainers.image.description="Checks Freebie Mode results and the Robinhood Chain setup"
LABEL org.opencontainers.image.licenses=MIT
WORKDIR /checker
COPY package.json verify.ts chain.ts solana.ts ./
COPY src ./src
USER node
ENTRYPOINT ["node", "--experimental-strip-types"]
CMD ["verify.ts"]
