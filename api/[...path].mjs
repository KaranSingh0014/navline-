import { handleRequest } from "../web/server.mjs";

export default async function handler(req, res) {
  await handleRequest(req, res);
}

export const config = {
  maxDuration: 120,
};
