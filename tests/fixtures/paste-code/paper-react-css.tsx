export default function HeroFrame() {
  return (
    <div
      style={{
        position: 'relative',
        display: 'flex',
        flexDirection: 'column',
        alignItems: 'flex-start',
        justifyContent: 'flex-start',
        rowGap: '32px',
        width: '1024px',
        height: '640px',
        background: '#FFFFFF',
        padding: '96px 64px',
        overflow: 'hidden'
      }}
    >
      <div
        style={{
          display: 'flex',
          flexDirection: 'row',
          alignItems: 'center',
          columnGap: '12px',
          borderRadius: '9999px',
          border: '1px solid #E5E5E5',
          background: '#FAFAFA',
          padding: '8px 16px'
        }}
      >
        <div
          style={{ width: '8px', height: '8px', borderRadius: '9999px', background: '#22C55E' }}
        />
        <span
          style={{
            fontFamily: 'Inter',
            fontSize: '13px',
            fontWeight: 500,
            lineHeight: '16px',
            color: '#404040'
          }}
        >
          v0.20 is out
        </span>
      </div>
      <h1
        style={{
          width: '720px',
          fontFamily: 'Inter',
          fontSize: '56px',
          fontWeight: 600,
          lineHeight: '64px',
          letterSpacing: '-1.5px',
          color: '#0A0A0A'
        }}
      >
        Design that ships as code
      </h1>
      <p
        style={{
          width: '560px',
          fontFamily: 'Inter',
          fontSize: '18px',
          fontWeight: 400,
          lineHeight: '28px',
          color: '#525252'
        }}
      >
        Paste React, Tailwind or HTML and keep editing it as layers.
      </p>
      <div style={{ display: 'flex', flexDirection: 'row', columnGap: '16px' }}>
        <div
          style={{
            display: 'flex',
            width: '160px',
            height: '48px',
            alignItems: 'center',
            justifyContent: 'center',
            borderRadius: '10px',
            background: '#4F46E5'
          }}
        >
          <span
            style={{
              fontFamily: 'Inter',
              fontSize: '15px',
              fontWeight: 500,
              color: '#FFFFFF'
            }}
          >
            Start designing
          </span>
        </div>
        <div
          style={{
            display: 'flex',
            width: '128px',
            height: '48px',
            alignItems: 'center',
            justifyContent: 'center',
            borderRadius: '10px',
            border: '1px solid #D4D4D4'
          }}
        >
          <span
            style={{
              fontFamily: 'Inter',
              fontSize: '15px',
              fontWeight: 500,
              color: '#0A0A0A'
            }}
          >
            Docs
          </span>
        </div>
      </div>
      <div
        style={{
          position: 'absolute',
          right: '32px',
          bottom: '32px',
          width: '160px',
          height: '120px',
          borderRadius: '16px',
          background: '#F5F5F5'
        }}
      />
    </div>
  )
}
