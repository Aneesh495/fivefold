const $=id=>document.getElementById(id);
const worker=new Worker("./worker.js",{type:"module"});
const pending=new Map();
let serial=0,state=null,busy=false,proposal=[],witness=[],cursor=0;
worker.onmessage=({data})=>{
  const wait=pending.get(data.id);if(!wait)return;pending.delete(data.id);clearTimeout(wait.timer);
  data.error?wait.reject(Error(data.error)):wait.resolve(data.value);
};
worker.onerror=()=>{
  for(const w of pending.values()){clearTimeout(w.timer);w.reject(Error("Native engine could not start."));}
  pending.clear();
};
function request(command){
  return new Promise((resolve,reject)=>{
    const id=++serial;const timer=setTimeout(()=>{pending.delete(id);reject(Error("Engine timed out; reload to restart this local session."));},30000);
    pending.set(id,{resolve,reject,timer});worker.postMessage({id,command});
  });
}
const same=(a,b)=>a.row===b.row&&a.col===b.col;
const name=(p,n)=>String.fromCharCode(65+p.col)+String(n-p.row);
function status(text,error=false){$("status").textContent=text;$("status").classList.toggle("error",error);}
function controls(){
  for(const id of ["profile","reset","spatial"])$(id).disabled=busy||!state;
  $("undo").disabled=busy||!state?.history.length;
  $("candidates").disabled=busy||!state||state.phase!=="Normal Play";
  $("propose").disabled=busy||proposal.length===0;
}
async function perform(command,onSuccess,success="Ready"){
  if(busy)return;busy=true;controls();status("Working…");
  try {const value=await request(command);onSuccess(value);status(success);}
  catch(e){status(e.message,true);}
  finally{busy=false;controls();}
}
function clearAnalysis(){
  witness=[];proposal=[];$("evidence").replaceChildren();$("ranked").replaceChildren();
  $("explanation").textContent="Enable Inspect and choose an intersection.";
  $("spatial-result").textContent="";
}
function draw(){
  const n=state.size;cursor=Math.min(cursor,n*n-1);
  const board=$("board"),hadFocus=board.contains(document.activeElement);
  board.style.setProperty("--n",n);
  board.setAttribute("aria-label",n+" by "+n+" Gomoku board");
  const nodes=state.cells.map((color,i)=>{
    const p={row:Math.floor(i/n),col:i%n};const button=document.createElement("button");
    button.className="cell "+(color||"")+(proposal.some(c=>same(c,p))||state.proposed.some(c=>same(c,p))?" proposed":"")+
      (witness.some(c=>same(c,p))?" witness":"")+(state.outcome?.winning_line?.some(c=>same(c,p))?" winning":"");
    button.type="button";button.dataset.coord=p.row+","+p.col;button.tabIndex=i===cursor?0:-1;
    button.setAttribute("aria-label",name(p,n)+" "+(color||"empty"));button.addEventListener("focus",()=>{cursor=i;});
    button.addEventListener("click",()=>activate(p));
    button.addEventListener("keydown",e=>{
      let target=null;const r=p.row,c=p.col;
      if(e.key==="ArrowRight")target=r*n+(c+1)%n;
      if(e.key==="ArrowLeft")target=r*n+(c+n-1)%n;
      if(e.key==="ArrowDown")target=((r+1)%n)*n+c;
      if(e.key==="ArrowUp")target=((r+n-1)%n)*n+c;
      if(e.repeat&&(e.key==="Enter"||e.key===" ")){e.preventDefault();return;}
      if(target!==null){e.preventDefault();board.children[cursor].tabIndex=-1;cursor=target;board.children[cursor].tabIndex=0;board.children[cursor].focus();}
    });
    return button;
  });board.replaceChildren(...nodes);if(hadFocus)board.children[cursor].focus();
  $("phase").textContent=state.phase;$("turn").textContent=state.to_move?state.to_move+" · "+state.active_seat.replaceAll("_"," "):state.active_seat.replaceAll("_"," ");
  $("rule-name").textContent=state.profile.display_name;$("rule-version").textContent=state.profile.version;
  $("limits").replaceChildren(...state.profile.policy_limits.map(x=>{const li=document.createElement("li");li.textContent=x;return li;}));
  $("outcome").textContent=state.outcome?.kind==="win"?state.outcome.winner_color+" wins":state.outcome?.kind==="draw"?"Draw":"";
  $("choices").replaceChildren(...state.choices.filter(a=>a.type==="swap_choice").map(a=>{
    const b=document.createElement("button");b.textContent=a.decision.replaceAll("_"," ");b.onclick=()=>apply(a);return b;
  }));
  $("propose").hidden=state.phase_code!=="propose";
  $("propose").textContent="Submit "+proposal.length+" proposed fifth moves";
  $("history").replaceChildren(...state.history.map(a=>{const li=document.createElement("li");li.textContent=a.coord?name(a.coord,n):a.decision?.replaceAll("_"," ")??a.type.replaceAll("_"," ");return li;}));
  controls();
}
function hydrate(value){state=value;clearAnalysis();draw();}
function apply(action){return perform({operation:"apply",action},hydrate,"Action accepted by native engine.");}
function activate(p){
  if(busy||!state)return;
  if($("inspect").checked)return perform({operation:"inspect",coord:p},value=>{
    witness=value.witness_coords;
    $("explanation").textContent=value.headline;
    $("evidence").replaceChildren(...value.details.map(x=>{const li=document.createElement("li");li.textContent=x;return li;}));draw();
  },"Inspection complete.");
  if(state.phase_code==="propose"){
    const i=proposal.findIndex(c=>same(c,p));if(i>=0)proposal.splice(i,1);
    else if(proposal.length<8&&!state.cells[p.row*state.size+p.col])proposal.push(p);
    draw();return;
  }
  if(state.phase_code==="select")return apply({type:"select_fifth_move",coord:p});
  if(state.phase_code!=="place"){status("Complete the current opening decision, or undo.",true);return;}
  return apply({type:"place_stone",coord:p});
}
$("propose").onclick=()=>apply({type:"propose_fifth_moves",candidates:proposal});
$("undo").onclick=()=>perform({operation:"undo"},hydrate,"Previous state restored.");
$("reset").onclick=()=>perform({operation:"new",profile:$("profile").value},hydrate,"New game.");
$("profile").onchange=$("reset").onclick;
$("inspect").onchange=()=>{witness=[];if(state)draw();};
$("candidates").onclick=()=>perform({operation:"candidates"},value=>{
  $("ranked").replaceChildren(...value.candidates.map(c=>{
    const li=document.createElement("li"),b=document.createElement("button");
    b.textContent=c.algebraic+" · "+(c.is_immediate_win?"immediate win":c.is_opp_immediate_win?"block":"priority "+c.priority);
    b.onclick=()=>apply({type:"place_stone",coord:c.coord});li.append(b);return li;
  }));
},"Native tactical ranking ready.");
$("spatial").onclick=()=>perform({operation:"spatial"},v=>{
  $("spatial-result").textContent=v.black_clusters.length+" black clusters · "+v.white_clusters.length+
      " white clusters · "+v.black_frontier.length+" / "+v.white_frontier.length+" frontier squares";
},"Native spatial analysis ready.");
(async()=>{try{
  const profiles=await request({operation:"profiles"});
  for(const p of profiles){const o=new Option(p.display_name,p.slug);$("profile").add(o);}
  $("profile").value="freestyle";hydrate(await request({operation:"state"}));status("Native engine ready.");
}catch(e){status(e.message,true);}})();
