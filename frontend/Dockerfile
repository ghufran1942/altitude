# syntax=docker/dockerfile:1
# Altitude frontend block: the built web app, served by nginx. nginx also
# forwards /api (HTTP and WebSocket) to the backend, so the browser sees
# one origin.
#   docker build -t altitude-frontend frontend

FROM node:20-alpine AS build
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY . .
# Same origin as the API.
ENV VITE_API_URL=/
RUN npm run build

FROM nginx:1.27-alpine
# BACKEND_URL: where nginx forwards /api. The nginx image fills
# /etc/nginx/templates/*.template from the environment at start.
ENV BACKEND_URL=http://backend:8080
COPY nginx.conf.template /etc/nginx/templates/default.conf.template
COPY --from=build /app/dist /usr/share/nginx/html
EXPOSE 80
HEALTHCHECK --interval=10s --timeout=3s --retries=3 \
  CMD wget -q -O /dev/null http://127.0.0.1/nginx-health || exit 1
