// Network settings: TURN relays, so phones on mobile data can reach the main screen.
//
// Phones on the same Wi-Fi as the main screen connect directly. A phone on mobile
// data usually can't, and needs a TURN server to relay the traffic.
//
// The Pages workflow rewrites this file at deploy time from repository
// settings (see README → Hosting → Phones on mobile data), so credentials
// never have to be committed. Locally it stays empty: direct links only.
export default {
  // A URL that returns a JSON array of RTCIceServer objects, fetched when
  // linking (e.g. a Metered.ca "TURN credentials" URL with its API key).
  turnCredentialsUrl: '',
  // Fixed extra ICE servers, e.g. { urls: 'turn:turn.example.com:443?transport=tcp', username, credential }.
  iceServers: [],
};
