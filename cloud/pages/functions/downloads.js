/** The download counter lives in the rooms worker. */
export const onRequest = ({ request, env }) => env.ROOMS_WORKER.fetch(request);
