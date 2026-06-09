/* Shared wireframe shell — activity bar, titlebar, dock, composer, helpers.
   Exported to window for the screen files to reuse. */

function WFCmdk(){
  return (
    <div className="cmdk"><span className="g">›</span><span>Command</span><span className="k">⌘K</span></div>
  );
}

function ProjDot({c}){
  return <div className="it proj" style={{background:c, border:'none', width:14, height:14}}></div>;
}

function WFRail({active='home'}){
  return (
    <div className="rail">
      <div className="mark">◆</div>
      <div className={"it"+(active==='home'?' on':'')}>⌂</div>
      <div className={"it"+(active==='inbox'?' on':'')}>✉<span className="badge">2</span></div>
      <ProjDot c="var(--green)"/>
      <ProjDot c="var(--amber)"/>
      <ProjDot c="var(--ink4)"/>
      <div className="sp"></div>
      <div className="it">+</div>
      <div className={"it"+(active==='settings'?' on':'')}>⚙</div>
    </div>
  );
}

function WFCrumbs({items}){
  return (
    <div className="switcher">
      {items.map((it,i)=>(
        <React.Fragment key={i}>
          {i>0 && <span className="sl">/</span>}
          <span className={"sg"+(it.here?' here':'')}>{it.label}</span>
        </React.Fragment>
      ))}
    </div>
  );
}

function IcoHub(){return(<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round"><rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/></svg>);}
function IcoInbox(){return(<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round"><path d="M22 12h-6l-2 3h-4l-2-3H2"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/></svg>);}
function IcoGear(){return(<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>);}

function IcoChevron({open}){return(<svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" style={{transform:open?'none':'rotate(-90deg)'}}><path d="M6 9l6 6 6-6"/></svg>);}

function WFSidebar({project='wrkbelt', goal=null, dest=null, onClose}){
  return (
    <div className="sidenav">
      <div className="sn-head"><span className="sn-mark">◆</span><span className="sn-ws">orc</span><span className="sn-collapse" onClick={onClose} title="Collapse">⟨</span></div>
      <div className="sn-group">
        <div className={"sn-item"+(dest==='hub'?' on':'')}><span className="sn-ic"><IcoHub/></span>Hub</div>
        <div className={"sn-item"+(dest==='inbox'?' on':'')}><span className="sn-ic"><IcoInbox/></span>Inbox<span className="sn-ct">3</span></div>
      </div>
      <div className="sn-sec">Projects<span className="sn-add">+</span></div>
      <div className={"sn-proj"+((project==='wrkbelt' && !dest && !goal)?' on':'')}><span className="sn-cx"><IcoChevron open/></span><span className="sn-pn">wrkbelt</span><span className="sn-meta">3 active</span></div>
      <div className="sn-goals">
        <div className={"sn-goal"+(goal==='auth'?' on':'')}><span className="sn-gn">auth-redesign</span><span className="sn-gs blue">Reviewing</span></div>
        <div className={"sn-goal"+(goal==='rate'?' on':'')}><span className="sn-gn">rate-limiting</span><span className="sn-gs red">Blocked</span></div>
        <div className={"sn-goal"+(goal==='sess'?' on':'')}><span className="sn-gn">session-timeout</span><span className="sn-gs green">Building</span></div>
      </div>
      <div className="sn-proj"><span className="sn-cx"><IcoChevron/></span><span className="sn-pn">api-gateway</span><span className="sn-meta alert">1 stalled</span></div>
      <div className="sn-proj"><span className="sn-cx"><IcoChevron/></span><span className="sn-pn">mobile-app</span><span className="sn-meta">1 active</span></div>
      <div className="sn-proj recede"><span className="sn-cx"><IcoChevron/></span><span className="sn-pn">docs-site</span><span className="sn-meta">Idle</span></div>
      <div className="sn-grow"></div>
      <div className="sn-foot"><div className="sn-item"><span className="sn-ic"><IcoGear/></span>Settings</div><span className="sn-user">SM</span></div>
    </div>
  );
}

function WFTopbar({crumbs, collapsed, onOpen}){
  return (
    <div className="topbar">
      <div style={{display:'flex',alignItems:'center',gap:11,minWidth:0}}>
        {collapsed && <span className="tb-expand" onClick={onOpen} title="Open sidebar">☰</span>}
        <WFCrumbs items={crumbs}/>
      </div>
      <div className="tb-right">
        <span className="tb-live"><span className="pulse"></span>4 live</span>
        <WFCmdk/>
      </div>
    </div>
  );
}

function WFComposer({status, btn, drive=false}){
  return (
    <div className="composer">
      <div className="status">{status}</div>
      <div className="box">
        <span>Message…</span>
        <div className="ctl">
          {!drive && <span className="btn">Stop</span>}
          <span className={"btn "+(drive?'send':'queue')}>{btn}</span>
        </div>
      </div>
    </div>
  );
}

function WFDock({who='captain', reach=null, collapsed=false, children, composer}){
  if(collapsed){
    return <div className="dock collapsed"><div className="dock-handle"><span className="dh-exp">‹</span><span className="nub"></span><span className="dh-label">{who}</span></div></div>;
  }
  return (
    <div className="dock">
      <div className="dock-head">
        <span className="dh-l">{reach ? <>talking to: <span className="who">{reach}</span></> : <span className="who">{who}</span>}{!reach && <span className="hnub"></span>}</span>
        <span>{reach ? <span className="dock-reach">← back to {who}</span> : <span style={{color:'var(--ink4)'}}>⌄</span>}</span>
      </div>
      <div className="dock-stream">{children}</div>
      {composer}
    </div>
  );
}

function WFShell({active, crumbs, dock=null, children, overlay=null, side={}, collapsedSide=false}){
  const [open,setOpen] = React.useState(!collapsedSide);
  return (
    <div className="wf has-side">
      {open && <WFSidebar {...side} onClose={()=>setOpen(false)}/>}
      <div className="shell-main">
        <WFTopbar crumbs={crumbs} collapsed={!open} onOpen={()=>setOpen(true)}/>
        <div className="body">
          <div className="main">{children}</div>
          {dock}
        </div>
      </div>
      {overlay}
    </div>
  );
}

/* phase progress underline for goal cards */
function Prog({done,total,color}){
  return (
    <div style={{display:'flex',gap:2,marginTop:7}}>
      {Array.from({length:total}).map((_,i)=>(
        <div key={i} style={{height:3,flex:1,borderRadius:2,background:i<done?color:'var(--stroke)'}}/>
      ))}
    </div>
  );
}

/* 8-phase lifecycle rail */
function IcoSpin(){return(<svg className="spin" viewBox="0 0 24 24" width="11" height="11" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round"><path d="M21 12a9 9 0 1 1-6.219-8.56"/></svg>);}
function Rail8({current}){
  const phases=['Investigate','Plan','Decompose','Dispatch','Setup','Build','Review','Deliver'];
  return (
    <div className="rail8">
      {phases.map((p,i)=>{
        const cls = i<current?'done':(i===current?'now':'');
        return (
          <div className={"phase "+cls} key={i}>
            <div className="node">{i<current?'✓':(i===current?<IcoSpin/>:'')}</div>
            {i<phases.length-1 && <span className="conn"></span>}
            <span className="nm">{p}</span>
          </div>
        );
      })}
    </div>
  );
}

Object.assign(window,{WFCmdk,WFRail,WFCrumbs,WFComposer,WFDock,WFShell,Prog,Rail8,ProjDot,WFTopbar,WFSidebar});
