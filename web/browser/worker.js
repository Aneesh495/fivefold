import init, { BrowserGame } from "./pkg/fivefold_browser.js";
const ready = init().then(() => new BrowserGame());
let queue = Promise.resolve();
self.onmessage = ({data}) => {
  queue=queue.then(async () => {
    try {
      const game=await ready;
      self.postMessage({id:data.id,...JSON.parse(game.dispatch(JSON.stringify(data.command)))});
    } catch(error) {self.postMessage({id:data.id,error:String(error.message??error)});}
  });
};
